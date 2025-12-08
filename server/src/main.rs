mod game;

use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::CorsLayer;

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use game::{Coordinate, GameState, Phase, PlayerId, ShotResult};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

/// Shared application state
#[derive(Clone)]
struct AppState {
    game: Arc<Mutex<GameState>>,
}

/// Simple healthcheck response used by /health
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

/// Response returned when a client tries to join the game
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum JoinResponse {
    Joined { player: PlayerId },
    GameFull,
}

/// Request body for /shoot
#[derive(Deserialize)]
struct ShootRequest {
    player: PlayerId,
    x: u8,
    y: u8,
}

/// Response body for /shoot
#[derive(Serialize)]
struct ShootResponse {
    result: ShotResult,
}

/// Request body for /place
#[derive(Deserialize)]
struct PlaceRequest {
    player: PlayerId,
    cells: Vec<Coordinate>,
}

/// Response body for /place
#[derive(Serialize)]
struct PlaceResponse {
    success: bool,
    message: String,
}

/// GET /health -> {"status": "ok"}
async fn healthcheck() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

/// GET /state - returns the full GameState as JSON
async fn get_state(State(state): State<AppState>) -> Json<GameState> {
    let game = state.game.lock().await;
    Json(game.clone())
}

/// POST /join - tries to assign the client as Player1 or Player2
async fn join(State(state): State<AppState>) -> Json<JoinResponse> {
    let mut game = state.game.lock().await;

    let response = if !game.player1_joined {
        game.player1_joined = true;
        JoinResponse::Joined {
            player: PlayerId::Player1,
        }
    } else if !game.player2_joined {
        game.player2_joined = true;
        JoinResponse::Joined {
            player: PlayerId::Player2,
        }
    } else {
        // Both players are already present
        JoinResponse::GameFull
    };

    Json(response)
}

/// POST /shoot
/// Applies a shot from the given player to (x, y) and returns the result
async fn shoot(
    State(state): State<AppState>,
    Json(req): Json<ShootRequest>,
) -> Json<ShootResponse> {
    let mut game = state.game.lock().await;

    // Validate coordinates.
    let Some(coord) = Coordinate::new(req.x, req.y) else {
        return Json(ShootResponse {
            result: ShotResult::InvalidCoordinate,
        });
    };

    let result = game.shoot(req.player, coord);

    Json(ShootResponse { result })
}

/// POST /place - place ships for a given player.
async fn place(
    State(state): State<AppState>,
    Json(req): Json<PlaceRequest>,
) -> Json<PlaceResponse> {
    let mut game = state.game.lock().await;

    // Allow placing ships only before the game starts
    if game.phase != Phase::WaitingForPlayers {
        return Json(PlaceResponse {
            success: false,
            message: "Cannot place ships after game has started or finished".into(),
        });
    }

    // Enforce that the player must join before placing ships
    match req.player {
        PlayerId::Player1 if !game.player1_joined => {
            return Json(PlaceResponse {
                success: false,
                message: "Player1 must join before placing ships".into(),
            });
        }
        PlayerId::Player2 if !game.player2_joined => {
            return Json(PlaceResponse {
                success: false,
                message: "Player2 must join before placing ships".into(),
            });
        }
        _ => {}
    }

    if let Err(err) = game.place_ships(req.player, &req.cells) {
        return Json(PlaceResponse {
            success: false,
            message: err,
        });
    }

    // Mark that this player has finished ship placement
    match req.player {
        PlayerId::Player1 => game.player1_ships_placed = true,
        PlayerId::Player2 => game.player2_ships_placed = true,
    }

    // If both players have valid fleets, start the game
    if game.player1_ships_placed && game.player2_ships_placed {
        game.phase = Phase::InProgress;
        game.current_player = PlayerId::Player1; // could also randomize
    }

    Json(PlaceResponse {
        success: true,
        message: "Ships placed".into(),
    })
}

#[tokio::main]
async fn main() {
    // Initial game state
    let initial_state = GameState::new();

    let app_state = AppState {
        game: Arc::new(Mutex::new(initial_state)),
    };

    // Define HTTP routes and shared state
    let app = Router::new()
        .route("/health", get(healthcheck))
        .route("/state", get(get_state))
        .route("/join", post(join))
        .route("/shoot", post(shoot))
        .route("/place", post(place))
        .with_state(app_state)
        // Allow requests from the frontend
        .layer(CorsLayer::permissive());

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server listening on http://{}", addr);

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app)
        .await
        .expect("server error");
}
