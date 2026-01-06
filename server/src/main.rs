mod game;

use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

use game::{CellState, Coordinate, GameState, Phase, PlayerId, ShotResult, BOARD_SIZE};
use battleship_common::{RoomInfo, ServerEvent as WsServerEvent, Coordinate as WsCoordinate, PlayerId as WsPlayerId, ShotResult as WsShotResult};
use serde::{Deserialize, Serialize};
use tokio::{
    net::TcpListener,
    sync::{broadcast, RwLock},
};
use tower_http::cors::CorsLayer;
use uuid::Uuid;

#[derive(Deserialize)]
struct WsQuery {
    token: String,
}

// One game room + auth + websocket broadcaster
#[derive(Clone)]
struct Room {
    game: GameState,
    tokens: [Option<String>; 2],
    tx: broadcast::Sender<WsServerEvent>,
}

// Shared application state
#[derive(Clone)]
struct AppState {
    rooms: Arc<RwLock<HashMap<Uuid, Room>>>,
}

// Simple healthcheck response used by /health
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

// Response returned when a client tries to join the game
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum JoinResponse {
    Joined { player: PlayerId, token: String },
    GameFull,
    NotFound,
}

// Request body for /shoot
#[derive(Deserialize)]
struct ShootRequest {
    x: u8,
    y: u8,
}

// Response body for /shoot
#[derive(Serialize)]
struct ShootResponse {
    result: ShotResult,
}

// Request body for /place
#[derive(Deserialize)]
struct PlaceRequest {
    cells: Vec<Coordinate>,
}

// Response body for /place
#[derive(Serialize)]
struct PlaceResponse {
    success: bool,
    message: String,
}

// Response body for /games (create game)
#[derive(Serialize)]
struct CreateGameResponse {
    game_id: Uuid,
}

// GET /health -> {"status": "ok"}
async fn healthcheck() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

// Extract Bearer token from Authorization header
fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let v = headers.get("Authorization")?.to_str().ok()?;
    let v = v.strip_prefix("Bearer ")?;
    Some(v.to_string())
}

// Resolve player id from token
fn player_from_token(room: &Room, token: &str) -> Option<PlayerId> {
    if room.tokens[0].as_deref() == Some(token) {
        Some(PlayerId::Player1)
    } else if room.tokens[1].as_deref() == Some(token) {
        Some(PlayerId::Player2)
    } else {
        None
    }
}

// Helper: notify websocket listeners that state changed
fn notify(room: &Room, ev: WsServerEvent) {
    let _ = room.tx.send(ev);
}

fn to_ws_player(p: PlayerId) -> WsPlayerId {
    match p {
        PlayerId::Player1 => WsPlayerId::Player1,
        PlayerId::Player2 => WsPlayerId::Player2,
    }
}

fn to_ws_coord(c: Coordinate) -> WsCoordinate {
    WsCoordinate { x: c.x, y: c.y }
}

fn to_ws_shot_result(r: ShotResult) -> WsShotResult {
    match r {
        ShotResult::Hit => WsShotResult::Hit,
        ShotResult::Miss => WsShotResult::Miss,
        ShotResult::Sunk => WsShotResult::Sunk,
        ShotResult::Win => WsShotResult::Win,
        ShotResult::AlreadyShot => WsShotResult::AlreadyShot,
        ShotResult::InvalidCoordinate => WsShotResult::InvalidCoordinate,
        ShotResult::GameNotInProgress => WsShotResult::GameNotInProgress,
        ShotResult::OutOfTurn => WsShotResult::OutOfTurn,
    }
}

async fn create_game(State(state): State<AppState>) -> Json<CreateGameResponse> {
    let mut rooms = state.rooms.write().await;

    let id = Uuid::new_v4();
    let (tx, _rx) = broadcast::channel::<WsServerEvent>(64);

    let room = Room {
        game: GameState::new(),
        tokens: [None, None],
        tx,
    };

    rooms.insert(id, room);

    Json(CreateGameResponse { game_id: id })
}

async fn list_games(State(state): State<AppState>) -> Json<Vec<RoomInfo>> {
    let rooms = state.rooms.read().await;

    let mut out: Vec<RoomInfo> = rooms
        .iter()
        .map(|(id, room)| RoomInfo {
            game_id: id.to_string(),
            phase: match room.game.phase {
                Phase::WaitingForPlayers => battleship_common::Phase::WaitingForPlayers,
                Phase::InProgress => battleship_common::Phase::InProgress,
                Phase::Finished => battleship_common::Phase::Finished,
            },
            p1_joined: room.game.players[0].joined,
            p2_joined: room.game.players[1].joined,
        })
        .collect();

    out.sort_by(|a, b| b.game_id.cmp(&a.game_id));

    Json(out)
}

async fn join_game(Path(game_id): Path<Uuid>, State(state): State<AppState>) -> Json<JoinResponse> {
    let mut rooms = state.rooms.write().await;

    let Some(room) = rooms.get_mut(&game_id) else {
        return Json(JoinResponse::NotFound);
    };

    let p1 = PlayerId::Player1.idx();
    let p2 = PlayerId::Player2.idx();

    let player = if !room.game.players[p1].joined {
        room.game.players[p1].joined = true;
        PlayerId::Player1
    } else if !room.game.players[p2].joined {
        room.game.players[p2].joined = true;
        PlayerId::Player2
    } else {
        return Json(JoinResponse::GameFull);
    };

    let token = Uuid::new_v4().to_string();
    room.tokens[player.idx()] = Some(token.clone());

    notify(
        room,
        WsServerEvent::PlayerJoined {
            player: to_ws_player(player),
        },
    );

    Json(JoinResponse::Joined { player, token })
}

async fn get_state(
    Path(game_id): Path<Uuid>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<GameState>, StatusCode> {
    let rooms = state.rooms.read().await;
    let room = rooms.get(&game_id).ok_or(StatusCode::NOT_FOUND)?;

    let token = bearer_token(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let me = player_from_token(room, &token).ok_or(StatusCode::FORBIDDEN)?;

    let mut view = room.game.clone();

    let enemy = me.other();
    let enemy_idx = enemy.idx();

    for y in 0..BOARD_SIZE {
        for x in 0..BOARD_SIZE {
            if view.players[enemy_idx].board.cells[y][x] == CellState::Ship {
                view.players[enemy_idx].board.cells[y][x] = CellState::Empty;
            }
        }
    }

    Ok(Json(view))
}

async fn shoot(
    Path(game_id): Path<Uuid>,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ShootRequest>,
) -> Result<Json<ShootResponse>, StatusCode> {
    let token = bearer_token(&headers).ok_or(StatusCode::UNAUTHORIZED)?;

    let mut rooms = state.rooms.write().await;
    let room = rooms.get_mut(&game_id).ok_or(StatusCode::NOT_FOUND)?;

    let me = player_from_token(room, &token).ok_or(StatusCode::FORBIDDEN)?;

    let Some(coord) = Coordinate::new(req.x, req.y) else {
        return Ok(Json(ShootResponse {
            result: ShotResult::InvalidCoordinate,
        }));
    };

    let prev_turn = room.game.current_player;
    let result = room.game.shoot(me, coord);
    let after_turn = room.game.current_player;

    notify(
        room,
        WsServerEvent::ShotResult {
            by: to_ws_player(me),
            at: to_ws_coord(coord),
            result: to_ws_shot_result(result),
        },
    );

    if matches!(result, ShotResult::Sunk | ShotResult::Win) {
        notify(
            room,
            WsServerEvent::ShipSunk {
                by: to_ws_player(me),
                at: to_ws_coord(coord),
            },
        );
    }

    if after_turn != prev_turn {
        notify(
            room,
            WsServerEvent::TurnChanged {
                current: to_ws_player(after_turn),
            },
        );
    }

    if matches!(result, ShotResult::Win) {
        notify(
            room,
            WsServerEvent::GameOver {
                winner: to_ws_player(me),
            },
        );
    }

    Ok(Json(ShootResponse { result }))
}


async fn place(
    Path(game_id): Path<Uuid>,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PlaceRequest>,
) -> Result<Json<PlaceResponse>, StatusCode> {
    let token = bearer_token(&headers).ok_or(StatusCode::UNAUTHORIZED)?;

    let mut rooms = state.rooms.write().await;
    let room = rooms.get_mut(&game_id).ok_or(StatusCode::NOT_FOUND)?;

    let me = player_from_token(room, &token).ok_or(StatusCode::FORBIDDEN)?;

    if room.game.phase != Phase::WaitingForPlayers {
        return Ok(Json(PlaceResponse {
            success: false,
            message: "Game already started".into(),
        }));
    }

    if !room.game.players[0].joined || !room.game.players[1].joined {
        return Ok(Json(PlaceResponse {
            success: false,
            message: "Player must join before placing ships".into(),
        }));
    }

    if let Err(err) = room.game.place_ships(me, &req.cells) {
        return Ok(Json(PlaceResponse {
            success: false,
            message: err,
        }));
    }

    room.game.players[me.idx()].ships_placed = true;

    let prev_phase = room.game.phase;

    if room.game.players[0].ships_placed && room.game.players[1].ships_placed {
        room.game.phase = Phase::InProgress;
        room.game.current_player = PlayerId::Player1;
    }

    notify(
        room,
        WsServerEvent::ShipsPlaced {
            player: to_ws_player(me),
        },
    );

    if prev_phase != room.game.phase && room.game.phase == Phase::InProgress {
        notify(
            room,
            WsServerEvent::GameStarted {
                current: to_ws_player(room.game.current_player),
            },
        );
    }

    Ok(Json(PlaceResponse {
        success: true,
        message: "Ships placed".into(),
    }))
}


async fn ws_handler(
    Path(game_id): Path<Uuid>,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    let token = if !q.token.is_empty() {
        q.token
    } else {
        bearer_token(&headers).ok_or(StatusCode::UNAUTHORIZED)?
    };

    let rx = {
        let rooms = state.rooms.read().await;
        let room = rooms.get(&game_id).ok_or(StatusCode::NOT_FOUND)?;

        player_from_token(room, &token).ok_or(StatusCode::FORBIDDEN)?;

        room.tx.subscribe()
    };

    Ok(ws.on_upgrade(move |socket| ws_loop(socket, rx)))
}

async fn ws_loop(mut socket: WebSocket, mut rx: broadcast::Receiver<WsServerEvent>) {
    let _ = socket
        .send(Message::Text(
            serde_json::to_string(&WsServerEvent::StateChanged)
                .unwrap_or_else(|_| r#"{"type":"stateChanged"}"#.to_string()),
        ))
        .await;

    loop {
        tokio::select! {
            ev = rx.recv() => {
                let Ok(ev) = ev else { break; };
                let Ok(txt) = serde_json::to_string(&ev) else { continue; };
                if socket.send(Message::Text(txt)).await.is_err() {
                    break;
                }
            }

            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => { /* ignore */ }
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let app_state = AppState {
        rooms: Arc::new(RwLock::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/health", get(healthcheck))
        .route("/games", post(create_game).get(list_games))
        .route("/games/:id/join", post(join_game))
        .route("/games/:id/state", get(get_state))
        .route("/games/:id/shoot", post(shoot))
        .route("/games/:id/place", post(place))
        .route("/games/:id/ws", get(ws_handler))
        .with_state(app_state)
        .layer(CorsLayer::permissive());

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server listening on http://{}", addr);

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.expect("server error");
}
