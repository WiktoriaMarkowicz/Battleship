use gloo_net::http::Request;
use serde_json::json;

use crate::types::*;

/// Base URL of the backend server.
const BASE_URL: &str = "http://127.0.0.1:3000";

/// Fetches the full game state from the backend.
pub async fn get_state() -> Result<GameState, String> {
    let resp = Request::get(&format!("{BASE_URL}/state"))
        .send()
        .await
        .map_err(|e| format!("Request error /state: {e}"))?;

    resp.json::<GameState>()
        .await
        .map_err(|e| format!("JSON parse error /state: {e}"))
}

/// Attempts to join the game as Player1 or Player2.
pub async fn join_game() -> Result<JoinResponse, String> {
    let resp = Request::post(&format!("{BASE_URL}/join"))
        .send()
        .await
        .map_err(|e| format!("Request error /join: {e}"))?;

    resp.json::<JoinResponse>()
        .await
        .map_err(|e| format!("JSON parse error /join: {e}"))
}

/// Sends a shot attempt to the backend.
pub async fn shoot(player: PlayerId, x: u8, y: u8) -> Result<ShootResponse, String> {
    // Prepare JSON request body.
    let body = json!({
        "player": player,
        "x": x,
        "y": y,
    })
    .to_string();

    let req = Request::post(&format!("{BASE_URL}/shoot"))
        .header("Content-Type", "application/json")
        .body(body)
        .map_err(|e| format!("Error building request /shoot: {e}"))?;

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Request error /shoot: {e}"))?;

    resp.json::<ShootResponse>()
        .await
        .map_err(|e| format!("JSON parse error /shoot: {e}"))
}

/// Sends the player's ship placement to the backend.
pub async fn place_ships(
    player: PlayerId,
    cells: &[(u8, u8)],
) -> Result<PlaceResponse, String> {
    // Convert the list of tuples into JSON objects: {x:..., y:...}
    let cells_json: Vec<_> = cells
        .iter()
        .map(|(x, y)| json!({ "x": *x, "y": *y }))
        .collect();

    let body = json!({
        "player": player,
        "cells": cells_json,
    })
    .to_string();

    let req = Request::post(&format!("{BASE_URL}/place"))
        .header("Content-Type", "application/json")
        .body(body)
        .map_err(|e| format!("Error building request /place: {e}"))?;

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Request error /place: {e}"))?;

    resp.json::<PlaceResponse>()
        .await
        .map_err(|e| format!("JSON parse error /place: {e}"))
}
