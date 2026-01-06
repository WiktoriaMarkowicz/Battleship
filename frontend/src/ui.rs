use battleship_common::*;
use yew::prelude::*;

// Returns CSS style for player's own board cells
pub fn cell_style(cell: &CellState) -> &'static str {
    match cell {
        CellState::Empty => {
            "width:24px;height:24px;border:1px solid #aaa;background:#f0f0f0;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;"
        }
        CellState::Ship => {
            "width:24px;height:24px;border:1px solid #aaa;background:#87ceeb;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;"
        }
        CellState::Hit => {
            "width:24px;height:24px;border:1px solid #aaa;background:#ff6961;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;animation: bs-pop 180ms ease;"
        }
        CellState::Miss => {
            "width:24px;height:24px;border:1px solid #aaa;background:#d3d3d3;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;animation: bs-fade 180ms ease;"
        }
    }
}

// Returns CSS style for opponent board cells
pub fn enemy_cell_style(cell: &CellState) -> &'static str {
    match cell {
        CellState::Hit => {
            "width:24px;height:24px;border:1px solid #aaa;background:#ff6961;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;animation: bs-pop 180ms ease;"
        }
        CellState::Miss => {
            "width:24px;height:24px;border:1px solid #aaa;background:#d3d3d3;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;animation: bs-fade 180ms ease;"
        }
        CellState::Empty | CellState::Ship => {
            "width:24px;height:24px;border:1px solid #aaa;background:#f0f0f0;cursor:pointer;transition:background-color 200ms ease, transform 120ms ease;"
        }
    }
}

// Converts game phase to a readable label
pub fn phase_label(phase: &Phase) -> &'static str {
    match phase {
        Phase::WaitingForPlayers => "Waiting for players / ship placement",
        Phase::InProgress => "Game in progress",
        Phase::Finished => "Game finished",
    }
}

// Converts player id to readable label
pub fn player_id_label(p: &PlayerId) -> &'static str {
    match p {
        PlayerId::Player1 => "Player 1",
        PlayerId::Player2 => "Player 2",
    }
}

// Converts shot result to readable UI message
pub fn shot_result_label(r: &ShotResult) -> &'static str {
    match r {
        ShotResult::Hit => "Hit!",
        ShotResult::Miss => "Miss",
        ShotResult::Sunk => "Ship sunk!",
        ShotResult::Win => "You sank the last ship – you win!",
        ShotResult::AlreadyShot => "You already fired here",
        ShotResult::InvalidCoordinate => "Invalid coordinate",
        ShotResult::GameNotInProgress => "Game is not in progress",
        ShotResult::OutOfTurn => "It's not your turn",
    }
}

// Creates an empty ship-placement grid
pub fn empty_placement() -> [[bool; BOARD_SIZE]; BOARD_SIZE] {
    [[false; BOARD_SIZE]; BOARD_SIZE]
}

pub fn render_board(
    cells: &[[CellState; BOARD_SIZE]; BOARD_SIZE],
    style_fn: fn(&CellState) -> &'static str,
    on_cell: Option<Callback<(usize, usize)>>,
) -> Html {
    html! {
        <table style="border-collapse: collapse;">
            <tbody>
            {
                for (0..BOARD_SIZE).map(|y| html! {
                    <tr>
                        {
                            for (0..BOARD_SIZE).map(|x| {
                                let cell = cells[y][x].clone();
                                let style = style_fn(&cell);

                                let onclick = on_cell.as_ref().map(|cb| {
                                    let cb = cb.clone();
                                    Callback::from(move |_| cb.emit((x, y)))
                                });

                                html! { <td style={style} {onclick}></td> }
                            })
                        }
                    </tr>
                })
            }
            </tbody>
        </table>
    }
}
