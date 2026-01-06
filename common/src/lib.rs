use serde::{Deserialize, Serialize};

pub const BOARD_SIZE: usize = 10;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coordinate {
    pub x: u8,
    pub y: u8,
}

impl Coordinate {
    // Creates a coordinate only if (x, y) lies within board boundaries.
    pub fn new(x: u8, y: u8) -> Option<Self> {
        if (x as usize) < BOARD_SIZE && (y as usize) < BOARD_SIZE {
            Some(Self { x, y })
        } else {
            None
        }
    }
}

// Minimal room metadata exposed to the lobby view.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RoomInfo {
    pub game_id: String,
    pub phase: Phase,
    pub p1_joined: bool,
    pub p2_joined: bool,
}

// Identifies a player within a game room.
// Used both for indexing internal state and for client–server communication.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum PlayerId {
    Player1,
    Player2,
}

impl PlayerId {
    pub fn idx(self) -> usize {
        match self {
            PlayerId::Player1 => 0,
            PlayerId::Player2 => 1,
        }
    }

    pub fn other(self) -> PlayerId {
        match self {
            PlayerId::Player1 => PlayerId::Player2,
            PlayerId::Player2 => PlayerId::Player1,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum Phase {
    WaitingForPlayers,
    InProgress,
    Finished,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum CellState {
    Empty,
    Ship,
    Hit,
    Miss,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Board {
    pub cells: [[CellState; BOARD_SIZE]; BOARD_SIZE],
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PlayerState {
    pub board: Board,
    pub joined: bool,
    pub ships_placed: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GameState {
    pub phase: Phase,
    pub players: [PlayerState; 2],
    pub current_player: PlayerId,
    pub winner: Option<PlayerId>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum JoinResponse {
    Joined { player: PlayerId, token: String },
    GameFull,
    NotFound,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum ShotResult {
    Hit,
    Miss,
    Sunk,
    Win,
    AlreadyShot,
    InvalidCoordinate,
    GameNotInProgress,
    OutOfTurn,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ShootResponse {
    pub result: ShotResult,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct PlaceResponse {
    pub success: bool,
    pub message: String,
}

/// Events sent from the server to clients over WebSocket.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum ServerEvent {
    StateChanged,
    PlayerJoined { player: PlayerId },
    ShipsPlaced { player: PlayerId },
    ShotResult { by: PlayerId, at: Coordinate, result: ShotResult },
    ShipSunk { by: PlayerId, at: Coordinate },
    TurnChanged { current: PlayerId },
    GameStarted { current: PlayerId },
    GameOver { winner: PlayerId },
}
