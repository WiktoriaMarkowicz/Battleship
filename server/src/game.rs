use serde::{Deserialize, Serialize};

/// Size of the Battleship board
pub const BOARD_SIZE: usize = 10;

/// Possible states of a single cell on the board
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellState {
    Empty,
    Ship,
    Hit,
    Miss,
}

/// Coordinate on the board
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coordinate {
    pub x: u8,
    pub y: u8,
}

impl Coordinate {
    /// Creates a coordinate only if (x, y) lies within board boundaries
    pub fn new(x: u8, y: u8) -> Option<Self> {
        if (x as usize) < BOARD_SIZE && (y as usize) < BOARD_SIZE {
            Some(Self { x, y })
        } else {
            None
        }
    }
}

/// Representation of a player's board
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub cells: [[CellState; BOARD_SIZE]; BOARD_SIZE],
}

impl Board {
    /// Creates a new empty board
    pub fn empty() -> Self {
        Self {
            cells: [[CellState::Empty; BOARD_SIZE]; BOARD_SIZE],
        }
    }

    /// Returns the value of a cell at a given coordinate
    pub fn get(&self, coord: Coordinate) -> CellState {
        self.cells[coord.y as usize][coord.x as usize]
    }

    /// Sets a cell to a given state
    pub fn set(&mut self, coord: Coordinate, state: CellState) {
        self.cells[coord.y as usize][coord.x as usize] = state;
    }

    /// Applies a shot to this board and returns the result
    pub fn shoot(&mut self, coord: Coordinate) -> ShotResult {
        use CellState::*;
        match self.get(coord) {
            Hit | Miss => ShotResult::AlreadyShot,
            Empty => {
                self.set(coord, Miss);
                ShotResult::Miss
            }
            Ship => {
                self.set(coord, Hit);
                ShotResult::Hit
            }
        }
    }

    /// Checks whether the board still contains any unhit ship segments
    pub fn has_any_ships(&self) -> bool {
        for y in 0..BOARD_SIZE {
            for x in 0..BOARD_SIZE {
                if self.cells[y][x] == CellState::Ship {
                    return true;
                }
            }
        }
        false
    }

    /// Determines whether the entire ship containing the given coordinate has been completely hit.
    pub fn is_ship_sunk_at(&self, coord: Coordinate) -> bool {
        use CellState::*;

        let mut stack = vec![coord];
        let mut visited = [[false; BOARD_SIZE]; BOARD_SIZE];

        while let Some(c) = stack.pop() {
            let x = c.x as usize;
            let y = c.y as usize;

            if visited[y][x] {
                continue;
            }
            visited[y][x] = true;

            match self.cells[y][x] {
                Ship => {
                    // Still has an unhit piece of this ship - not sunk
                    return false;
                }
                Hit => {
                    // Explore orthogonal neighbors
                    let neighbors = [
                        (x as isize - 1, y as isize),
                        (x as isize + 1, y as isize),
                        (x as isize, y as isize - 1),
                        (x as isize, y as isize + 1),
                    ];

                    for (nx, ny) in neighbors {
                        if nx < 0 || ny < 0 {
                            continue;
                        }
                        let nx = nx as usize;
                        let ny = ny as usize;

                        if nx >= BOARD_SIZE || ny >= BOARD_SIZE {
                            continue;
                        }

                        let n_state = self.cells[ny][nx];
                        if (n_state == Ship || n_state == Hit) && !visited[ny][nx] {
                            stack.push(Coordinate {
                                x: nx as u8,
                                y: ny as u8,
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        // No unhit ship tiles found - ship is fully sunk
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerId {
    Player1,
    Player2,
}

/// Global game phase
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    WaitingForPlayers,
    InProgress,
    Finished,
}

/// Outcome of a shot
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// Entire game state stored on the server
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub phase: Phase,

    pub player1_board: Board,
    pub player2_board: Board,

    pub player1_joined: bool,
    pub player2_joined: bool,

    pub player1_ships_placed: bool,
    pub player2_ships_placed: bool,

    pub current_player: PlayerId,
    pub winner: Option<PlayerId>,
}

impl GameState {
    /// Creates a fresh game with two empty boards
    pub fn new() -> Self {
        let p1 = Board::empty();
        let p2 = Board::empty();

        Self {
            phase: Phase::WaitingForPlayers,
            player1_board: p1,
            player2_board: p2,
            player1_joined: false,
            player2_joined: false,
            player1_ships_placed: false,
            player2_ships_placed: false,
            current_player: PlayerId::Player1,
            winner: None,
        }
    }

    pub fn shoot(&mut self, shooter: PlayerId, coord: Coordinate) -> ShotResult {
        use ShotResult::*;

        // Shots are only allowed when the game is in progress
        if self.phase != Phase::InProgress {
            return GameNotInProgress;
        }

        // Enforce turn order
        if shooter != self.current_player {
            return OutOfTurn;
        }

        // Choose the opponent's board
        let enemy_board = match shooter {
            PlayerId::Player1 => &mut self.player2_board,
            PlayerId::Player2 => &mut self.player1_board,
        };

        let Some(c) = Coordinate::new(coord.x, coord.y) else {
            return InvalidCoordinate;
        };

        let base = enemy_board.shoot(c);

        match base {
            AlreadyShot | InvalidCoordinate => base,

            Miss => {
                // Miss - switch turn
                self.current_player = match self.current_player {
                    PlayerId::Player1 => PlayerId::Player2,
                    PlayerId::Player2 => PlayerId::Player1,
                };
                Miss
            }

            Hit => {
                if enemy_board.is_ship_sunk_at(c) {
                    if !enemy_board.has_any_ships() {
                        // Last ship destroyed - game over
                        self.phase = Phase::Finished;
                        self.winner = Some(shooter);
                        Win
                    } else {
                        Sunk
                    }
                } else {
                    Hit
                }
            }

            GameNotInProgress | OutOfTurn | Sunk | Win => base,
        }
    }

    /// Validates that the board contains a correct Battleship fleet,
    fn validate_fleet(board: &Board) -> bool {
        use CellState::*;

        let mut visited = [[false; BOARD_SIZE]; BOARD_SIZE];
        let mut ship_lengths = Vec::new();

        // Explore whole board
        for y in 0..BOARD_SIZE {
            for x in 0..BOARD_SIZE {
                if board.cells[y][x] == Ship && !visited[y][x] {
                    let mut cells = Vec::new();
                    let mut stack = vec![(x, y)];

                    while let Some((cx, cy)) = stack.pop() {
                        if visited[cy][cx] {
                            continue;
                        }
                        if board.cells[cy][cx] != Ship {
                            continue;
                        }
                        visited[cy][cx] = true;
                        cells.push((cx, cy));

                        let neighbors = [
                            (cx as isize - 1, cy as isize),
                            (cx as isize + 1, cy as isize),
                            (cx as isize, cy as isize - 1),
                            (cx as isize, cy as isize + 1),
                        ];

                        for (nx, ny) in neighbors {
                            if nx < 0 || ny < 0 {
                                continue;
                            }
                            let nx = nx as usize;
                            let ny = ny as usize;

                            if nx >= BOARD_SIZE || ny >= BOARD_SIZE {
                                continue;
                            }

                            if board.cells[ny][nx] == Ship && !visited[ny][nx] {
                                stack.push((nx, ny));
                            }
                        }
                    }

                    let len = cells.len();
                    if len == 0 {
                        continue;
                    }

                    // Check straight-line constraint
                    let same_x = cells.iter().all(|(cx, _)| *cx == cells[0].0);
                    let same_y = cells.iter().all(|(_, cy)| *cy == cells[0].1);

                    if !same_x && !same_y {
                        return false;
                    }

                    // Check that the ship does not touch other ships diagonally
                    for &(cx, cy) in &cells {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                if dx == 0 && dy == 0 {
                                    continue;
                                }
                                let nx_i = cx as isize + dx;
                                let ny_i = cy as isize + dy;

                                if nx_i < 0 || ny_i < 0 {
                                    continue;
                                }

                                let nx = nx_i as usize;
                                let ny = ny_i as usize;

                                if nx >= BOARD_SIZE || ny >= BOARD_SIZE {
                                    continue;
                                }

                                if board.cells[ny][nx] == Ship {
                                    let belongs_to_this_ship = cells
                                        .iter()
                                        .any(|&(sx, sy)| sx == nx && sy == ny);

                                    if !belongs_to_this_ship {
                                        return false; // touches another ship
                                    }
                                }
                            }
                        }
                    }

                    ship_lengths.push(len);
                }
            }
        }

        ship_lengths.sort_unstable();

        // Expected fleet: 4×1, 3×2, 2×3, 1×4
        let expected = vec![1, 1, 1, 1, 2, 2, 2, 3, 3, 4];

        ship_lengths == expected
    }

    /// Applies a ship placement sent by the player.
    pub fn place_ships(&mut self, player: PlayerId, coords: &[Coordinate]) -> Result<(), String> {
        use CellState::*;

        let board = match player {
            PlayerId::Player1 => &mut self.player1_board,
            PlayerId::Player2 => &mut self.player2_board,
        };

        // Clear board
        board.cells = [[Empty; BOARD_SIZE]; BOARD_SIZE];

        // Place ship segments
        for c in coords {
            if let Some(coord) = Coordinate::new(c.x, c.y) {
                board.set(coord, Ship);
            } else {
                return Err("Invalid coordinate in placement".into());
            }
        }

        // Validate the entire fleet structure
        if !Self::validate_fleet(board) {
            return Err("Invalid fleet: expected 1×4, 2×3, 3×2, 4×1 ships".into());
        }

        Ok(())
    }
}
