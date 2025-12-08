use serde::{Deserialize, Serialize};

/// Size of the Battleship board
pub const BOARD_SIZE: usize = 10;

/// Identifier for each player in a 2-player game
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub enum PlayerId {
    Player1,
    Player2,
}

/// Current game phase:
/// - WaitingForPlayers: players must join and place ships
/// - InProgress: players are shooting
/// - Finished: one player has won
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub enum Phase {
    WaitingForPlayers,
    InProgress,
    Finished,
}

/// State of a single cell on the board
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub enum CellState {
    Empty,
    Ship,
    Hit,
    Miss,
}

/// Representation of a player's board
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Board {
    pub cells: [[CellState; BOARD_SIZE]; BOARD_SIZE],
}

/// Full game state
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct GameState {
    pub phase: Phase,

    pub player1_board: Board,
    pub player2_board: Board,

    pub player1_joined: bool,
    pub player2_joined: bool,

    pub player1_ships_placed: bool,
    pub player2_ships_placed: bool,

    pub current_player: PlayerId,
    pub winner: Option<PlayerId>, // None until game is finished
}

#[derive(Deserialize, Debug)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum JoinResponse {
    Joined { player: PlayerId },
    GameFull,
}

/// Results of a shot action
#[derive(Deserialize, Debug)]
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

/// Structure returned by the backend after firing a shot.
#[derive(Deserialize, Debug)]
pub struct ShootResponse {
    pub result: ShotResult,
}

/// Response from ship placement endpoint (/place).
#[derive(Deserialize, Debug)]
pub struct PlaceResponse {
    pub success: bool,
    pub message: String,
}
