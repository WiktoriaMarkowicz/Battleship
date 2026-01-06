use gloo_net::http::Request;
use gloo_storage::{SessionStorage, Storage};
use serde_json::json;

use battleship_common::*;
use thiserror::Error;
use uuid::Uuid;

// Frontend-side error type for HTTP/WebSocket API calls.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("request failed: {0}")]
    Request(String),
    #[error("invalid response: {0}")]
    Parse(String),
    #[error("build request failed: {0}")]
    Build(String),
    #[error("missing auth token (join the game first)")]
    MissingToken,
}

pub type ApiResult<T> = Result<T, ApiError>;

fn base_url() -> String {
    std::option_env!("API_BASE_URL")
        .unwrap_or("http://127.0.0.1:3000")
        .to_string()
}

fn token_key(game_id: Uuid) -> String {
    format!("battleship:token:{}", game_id)
}

fn save_token(game_id: Uuid, token: &str) -> ApiResult<()> {
    SessionStorage::set(token_key(game_id), token.to_string())
        .map_err(|e| ApiError::Request(format!("sessionStorage set failed: {e:?}")))?;
    Ok(())
}

// Loads the stored auth token for this room (used by authenticated HTTP calls and WebSocket setup).
pub fn load_token(game_id: Uuid) -> ApiResult<String> {
    SessionStorage::get::<String>(token_key(game_id)).map_err(|_| ApiError::MissingToken)
}

fn auth_header(game_id: Uuid) -> ApiResult<String> {
    let token = load_token(game_id)?;
    Ok(format!("Bearer {}", token))
}

// WebSocket URL for a given room.
pub fn ws_url(game_id: Uuid, token: &str) -> String {
    let http = base_url();

    let ws_base = if let Some(rest) = http.strip_prefix("https://") {
        format!("wss://{}", rest)
    } else if let Some(rest) = http.strip_prefix("http://") {
        format!("ws://{}", rest)
    } else {
        format!("ws://{}", http)
    };

    format!("{}/games/{}/ws?token={}", ws_base, game_id, token)
}

#[derive(serde::Deserialize)]
pub struct CreateGameResponse {
    pub game_id: Uuid,
}

// Creates a new game room and returns its UUID.
pub async fn create_game() -> ApiResult<Uuid> {
    let resp = Request::post(&format!("{}/games", base_url()))
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    let data = resp
        .json::<CreateGameResponse>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))?;

    Ok(data.game_id)
}

// Lists active rooms for the lobby screen.
pub async fn list_games() -> ApiResult<Vec<RoomInfo>> {
    let resp = Request::get(&format!("{}/games", base_url()))
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    resp.json::<Vec<RoomInfo>>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))
}

// Fetches the game state for a given room.
pub async fn get_state(game_id: Uuid) -> ApiResult<GameState> {
    let auth = auth_header(game_id)?;

    let resp = Request::get(&format!("{}/games/{}/state", base_url(), game_id))
        .header("Authorization", &auth)
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    resp.json::<GameState>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))
}

// Joins the room, receives (player, token), and saves token into sessionStorage.
pub async fn join_game(game_id: Uuid) -> ApiResult<JoinResponse> {
    let resp = Request::post(&format!("{}/games/{}/join", base_url(), game_id))
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    let parsed = resp
        .json::<JoinResponse>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))?;

    if let JoinResponse::Joined { token, .. } = &parsed {
        save_token(game_id, token)?;
    }

    Ok(parsed)
}

// Fires a shot. Player is derived from token on server.
pub async fn shoot(game_id: Uuid, x: u8, y: u8) -> ApiResult<ShootResponse> {
    let auth = auth_header(game_id)?;

    let body = json!({
        "x": x,
        "y": y,
    })
    .to_string();

    let req = Request::post(&format!("{}/games/{}/shoot", base_url(), game_id))
        .header("Content-Type", "application/json")
        .header("Authorization", &auth)
        .body(body)
        .map_err(|e| ApiError::Build(e.to_string()))?;

    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    resp.json::<ShootResponse>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))
}

// Places ships. Player is derived from token on server.
pub async fn place_ships(game_id: Uuid, cells: &[(u8, u8)]) -> ApiResult<PlaceResponse> {
    let auth = auth_header(game_id)?;

    let cells_json: Vec<_> = cells
        .iter()
        .map(|(x, y)| json!({ "x": *x, "y": *y }))
        .collect();

    let body = json!({
        "cells": cells_json,
    })
    .to_string();

    let req = Request::post(&format!("{}/games/{}/place", base_url(), game_id))
        .header("Content-Type", "application/json")
        .header("Authorization", &auth)
        .body(body)
        .map_err(|e| ApiError::Build(e.to_string()))?;

    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::Request(e.to_string()))?;

    resp.json::<PlaceResponse>()
        .await
        .map_err(|e| ApiError::Parse(e.to_string()))
}
