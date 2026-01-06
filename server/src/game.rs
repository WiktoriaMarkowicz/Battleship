use serde::{Deserialize, Serialize};

// Size of the Battleship board
pub const BOARD_SIZE: usize = 10;

// Possible states of a single cell on the board
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellState {
    Empty,
    Ship,
    Hit,
    Miss,
}

// Coordinate on the board
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coordinate {
    pub x: u8,
    pub y: u8,
}

impl Coordinate {
    // Creates a coordinate only if (x, y) lies within board boundaries
    pub fn new(x: u8, y: u8) -> Option<Self> {
        if (x as usize) < BOARD_SIZE && (y as usize) < BOARD_SIZE {
            Some(Self { x, y })
        } else {
            None
        }
    }
}

// Representation of a player's board
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub cells: [[CellState; BOARD_SIZE]; BOARD_SIZE],
}

fn orth_neighbors(x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> {
    [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .filter_map(move |(dx, dy)| {
            let nx = x as isize + dx;
            let ny = y as isize + dy;

            if (0..BOARD_SIZE as isize).contains(&nx) && (0..BOARD_SIZE as isize).contains(&ny) {
                Some((nx as usize, ny as usize))
            } else {
                None
            }
        })
}

impl Board {
    pub fn empty() -> Self {
        Self {
            cells: [[CellState::Empty; BOARD_SIZE]; BOARD_SIZE],
        }
    }

    // Returns the value of a cell at a given coordinate
    pub fn get(&self, coord: Coordinate) -> CellState {
        self.cells[coord.y as usize][coord.x as usize]
    }

    // Sets a cell to a given state
    pub fn set(&mut self, coord: Coordinate, state: CellState) {
        self.cells[coord.y as usize][coord.x as usize] = state;
    }

    // Applies a shot to this board and returns the result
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

    // Checks whether the board still contains any unhit ship segments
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

    // Determines whether the entire ship containing the given coordinate has been completely hit.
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
                    return false;
                }
                Hit => {
                    for (nx, ny) in orth_neighbors(x, y) {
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

        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerState {
    pub board: Board,
    pub joined: bool,
    pub ships_placed: bool,
}

impl PlayerState {
    pub fn new() -> Self {
        Self {
            board: Board::empty(),
            joined: false,
            ships_placed: false,
        }
    }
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
    pub players: [PlayerState; 2],
    pub current_player: PlayerId,
    pub winner: Option<PlayerId>,
}

impl GameState {
    pub fn new() -> Self {
        Self {
            phase: Phase::WaitingForPlayers,
            players: [PlayerState::new(), PlayerState::new()],
            current_player: PlayerId::Player1,
            winner: None,
        }
    }

    pub fn shoot(&mut self, shooter: PlayerId, coord: Coordinate) -> ShotResult {
        use ShotResult::*;

        if self.phase != Phase::InProgress {
            return GameNotInProgress;
        }

        if shooter != self.current_player {
            return OutOfTurn;
        }

        let enemy = shooter.other();
        let enemy_board = &mut self.players[enemy.idx()].board;

        let Some(c) = Coordinate::new(coord.x, coord.y) else {
            return InvalidCoordinate;
        };

        let base = enemy_board.shoot(c);

        match base {
            AlreadyShot | InvalidCoordinate => base,

            Miss => {
                self.current_player = self.current_player.other();
                Miss
            }

            Hit => {
                if enemy_board.is_ship_sunk_at(c) {
                    if !enemy_board.has_any_ships() {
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

    // Validates that the board contains a correct Battleship fleet,
    fn validate_fleet(board: &Board) -> bool {
        use CellState::*;

        let mut visited = [[false; BOARD_SIZE]; BOARD_SIZE];
        let mut ship_lengths = Vec::new();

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

                        for (nx, ny) in orth_neighbors(cx, cy) {
                            if board.cells[ny][nx] == Ship && !visited[ny][nx] {
                                stack.push((nx, ny));
                            }
                        }
                    }

                    let len = cells.len();
                    if len == 0 {
                        continue;
                    }

                    let same_x = cells.iter().all(|(cx, _)| *cx == cells[0].0);
                    let same_y = cells.iter().all(|(_, cy)| *cy == cells[0].1);

                    if !same_x && !same_y {
                        return false;
                    }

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
                                    let belongs_to_this_ship =
                                        cells.iter().any(|&(sx, sy)| sx == nx && sy == ny);

                                    if !belongs_to_this_ship {
                                        return false;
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

        let expected: Vec<usize> = [(1, 4), (2, 3), (3, 2), (4, 1)]
            .into_iter()
            .flat_map(|(len, count)| std::iter::repeat(len).take(count))
            .collect();

        ship_lengths == expected
    }

    // Applies a ship placement sent by the player.
    pub fn place_ships(&mut self, player: PlayerId, coords: &[Coordinate]) -> Result<(), String> {
        use CellState::*;

        let board = &mut self.players[player.idx()].board;

        board.cells = [[Empty; BOARD_SIZE]; BOARD_SIZE];

        for c in coords {
            if let Some(coord) = Coordinate::new(c.x, c.y) {
                board.set(coord, Ship);
            } else {
                return Err("Invalid coordinate in placement".into());
            }
        }

        if !Self::validate_fleet(board) {
            return Err("Invalid fleet: expected 1×4, 2×3, 3×2, 4×1 ships".into());
        }

        Ok(())
    }
}
