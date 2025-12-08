mod types;
mod api;

use yew::prelude::*;
use wasm_bindgen_futures::spawn_local;
use gloo_timers::callback::Interval;

use types::*;
use api::*;

// ----- CELL RENDERING HELPERS -----

/// Returns CSS style for player's own board cells
fn cell_style(cell: &CellState) -> &'static str {
    match cell {
        CellState::Empty => {
            "width:24px;height:24px;border:1px solid #aaa;background:#f0f0f0;cursor:pointer;"
        }
        CellState::Ship => {
            "width:24px;height:24px;border:1px solid #aaa;background:#87ceeb;cursor:pointer;"
        }
        CellState::Hit => {
            "width:24px;height:24px;border:1px solid #aaa;background:#ff6961;cursor:pointer;"
        }
        CellState::Miss => {
            "width:24px;height:24px;border:1px solid #aaa;background:#d3d3d3;cursor:pointer;"
        }
    }
}

/// Returns CSS style for opponent board cells
fn enemy_cell_style(cell: &CellState) -> &'static str {
    match cell {
        CellState::Hit => {
            "width:24px;height:24px;border:1px solid #aaa;background:#ff6961;cursor:pointer;"
        }
        CellState::Miss => {
            "width:24px;height:24px;border:1px solid #aaa;background:#d3d3d3;cursor:pointer;"
        }
        CellState::Empty | CellState::Ship => {
            "width:24px;height:24px;border:1px solid #aaa;background:#f0f0f0;cursor:pointer;"
        }
    }
}

/// Converts game phase to a readable label
fn phase_label(phase: &Phase) -> &'static str {
    match phase {
        Phase::WaitingForPlayers => "Waiting for players / ship placement",
        Phase::InProgress => "Game in progress",
        Phase::Finished => "Game finished",
    }
}

/// Converts player id to readable label
fn player_id_label(p: &PlayerId) -> &'static str {
    match p {
        PlayerId::Player1 => "Player 1",
        PlayerId::Player2 => "Player 2",
    }
}

/// Converts shot result to readable UI message
fn shot_result_label(r: &ShotResult) -> &'static str {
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

/// Creates an empty ship-placement grid
fn empty_placement() -> [[bool; BOARD_SIZE]; BOARD_SIZE] {
    [[false; BOARD_SIZE]; BOARD_SIZE]
}

#[function_component(App)]
fn app() -> Html {
    // UI message shown to user (errors, info, join confirmation, etc.)
    let message = use_state(|| "".to_string());

    // Full game state received from the backend
    let game_state = use_state(|| None::<GameState>);

    // Player identity
    let joined_as = use_state(|| None::<PlayerId>);

    // Placement grid for placing ships
    let placement = use_state(empty_placement);

    {
        let game_state = game_state.clone();
        let message = message.clone();

        use_effect_with((), move |_| {
            // Helper - fetch latest /state from backend
            let fetch_state = {
                let game_state = game_state.clone();
                let message = message.clone();

                move || {
                    let game_state = game_state.clone();
                    let message = message.clone();

                    spawn_local(async move {
                        match get_state().await {
                            Ok(state) => game_state.set(Some(state)),
                            Err(err) => message.set(err),
                        }
                    });
                }
            };

            // Immediate first fetch
            fetch_state();

            // Periodic polling every 1 second
            let interval = Interval::new(1000, move || {
                fetch_state();
            });

            move || drop(interval)
        });
    }

    // ----- JOIN GAME -----
    let on_join_click = {
        let message = message.clone();
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();

        Callback::from(move |_| {
            let message = message.clone();
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();

            spawn_local(async move {
                match join_game().await {
                    Ok(JoinResponse::Joined { player }) => {
                        message.set(format!("Joined as {}", player_id_label(&player)));
                        joined_as.set(Some(player.clone()));

                        // Update local game state immediately
                        match get_state().await {
                            Ok(state) => game_state.set(Some(state)),
                            Err(err) => message.set(err),
                        }
                    }
                    Ok(JoinResponse::GameFull) => {
                        message.set("The game is already full".to_string());
                    }
                    Err(err) => message.set(err),
                }
            });
        })
    };

    // ----- SHOOT ON OPPONENT BOARD -----
    let on_enemy_cell_click = {
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();
        let message = message.clone();

        Callback::from(move |(x, y): (usize, usize)| {
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();
            let message = message.clone();

            // Must be joined before shooting
            let me = if let Some(p) = (*joined_as).clone() {
                p
            } else {
                message.set("Join the game first".to_string());
                return;
            };

            // Must have state loaded
            let state = if let Some(s) = (*game_state).clone() {
                s
            } else {
                message.set("Game state not loaded yet".to_string());
                return;
            };

            // Must place ships first
            let placed = match me {
                PlayerId::Player1 => state.player1_ships_placed,
                PlayerId::Player2 => state.player2_ships_placed,
            };

            if !placed {
                message.set("Place your ships first and click \"Confirm ships\"".to_string());
                return;
            }

            if state.phase != Phase::InProgress {
                message.set("Game has not started yet".to_string());
                return;
            }

            let msg = message.clone();
            let gs = game_state.clone();

            // Execute /shoot
            spawn_local(async move {
                match shoot(me, x as u8, y as u8).await {
                    Ok(resp) => {
                        msg.set(shot_result_label(&resp.result).to_string());

                        // Refresh state immediately
                        match get_state().await {
                            Ok(updated) => gs.set(Some(updated)),
                            Err(err) => msg.set(err),
                        }
                    }
                    Err(err) => msg.set(err),
                }
            });
        })
    };

    // ----- PLACE SHIP CELL -----
    let on_own_cell_click = {
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();
        let message = message.clone();
        let placement = placement.clone();

        Callback::from(move |(x, y): (usize, usize)| {
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();
            let message = message.clone();
            let placement = placement.clone();

            let me = if let Some(p) = (*joined_as).clone() {
                p
            } else {
                message.set("Join the game first".to_string());
                return;
            };

            let state = if let Some(s) = (*game_state).clone() {
                s
            } else {
                message.set("Game state not loaded yet".to_string());
                return;
            };

            // Only place ships before game starts
            if state.phase != Phase::WaitingForPlayers {
                message.set("Ships can only be placed before the game starts".to_string());
                return;
            }

            // Can't modify ships twice
            let placed = match me {
                PlayerId::Player1 => state.player1_ships_placed,
                PlayerId::Player2 => state.player2_ships_placed,
            };

            if placed {
                message.set("Your ships are already placed".to_string());
                return;
            }

            let mut grid = (*placement).clone();
            grid[y][x] = !grid[y][x];
            placement.set(grid);
        })
    };

    // ----- CONFIRM SHIP PLACEMENT -----
    let on_confirm_ships_click = {
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();
        let message = message.clone();
        let placement = placement.clone();

        Callback::from(move |_| {
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();
            let message = message.clone();
            let placement = placement.clone();

            let me = if let Some(p) = (*joined_as).clone() {
                p
            } else {
                message.set("Join the game first".to_string());
                return;
            };

            let state = if let Some(s) = (*game_state).clone() {
                s
            } else {
                message.set("Game state not loaded yet".to_string());
                return;
            };

            if state.phase != Phase::WaitingForPlayers {
                message.set("Cannot modify ships after the game starts".to_string());
                return;
            }

            let placed = match me {
                PlayerId::Player1 => state.player1_ships_placed,
                PlayerId::Player2 => state.player2_ships_placed,
            };

            if placed {
                message.set("Your ships are already placed".to_string());
                return;
            }

            let grid = (*placement).clone();

            // Gather placed cells into a list of coordinates
            let mut cells = Vec::new();
            for y in 0..BOARD_SIZE {
                for x in 0..BOARD_SIZE {
                    if grid[y][x] {
                        cells.push((x as u8, y as u8));
                    }
                }
            }

            if cells.is_empty() {
                message.set("You must place a full fleet (1×4, 2×3, 3×2, 4×1)".to_string());
                return;
            }

            let msg = message.clone();
            let gs = game_state.clone();

            // Submit placement to backend
            spawn_local(async move {
                match place_ships(me, &cells).await {
                    Ok(resp) => {
                        msg.set(resp.message);

                        // Refresh state after placement
                        match get_state().await {
                            Ok(updated) => gs.set(Some(updated)),
                            Err(err) => msg.set(err),
                        }
                    }
                    Err(err) => msg.set(err),
                }
            });
        })
    };

    // ----- PLAYER LABEL -----
    let joined_label = if let Some(p) = (*joined_as).clone() {
        format!("You are: {}", player_id_label(&p))
    } else {
        "Not joined".to_string()
    };

    // ----- BOARD RENDERING -----
    let board_view = if let Some(state) = (*game_state).clone() {
        let joined = (*joined_as).clone();

        // Determine perspective: own vs enemy board
        let (own_board, enemy_board, own_label, enemy_label) = match joined {
            Some(PlayerId::Player1) => (
                state.player1_board.clone(),
                state.player2_board.clone(),
                "Your board",
                "Enemy board",
            ),
            Some(PlayerId::Player2) => (
                state.player2_board.clone(),
                state.player1_board.clone(),
                "Your board",
                "Enemy board",
            ),
            None => (
                state.player1_board.clone(),
                state.player2_board.clone(),
                "Player1 board",
                "Player2 board",
            ),
        };

        // Whether player is currently placing ships
        let placement_grid = (*placement).clone();
        let placement_mode = if let Some(me) = &joined {
            let placed = match me {
                PlayerId::Player1 => state.player1_ships_placed,
                PlayerId::Player2 => state.player2_ships_placed,
            };
            state.phase == Phase::WaitingForPlayers && !placed
        } else {
            false
        };

        let winner_info = if let Some(w) = state.winner {
            html! {
                <p style="font-weight: bold; color: #ff6961;">
                    { format!("Game over! Winner: {}", player_id_label(&w)) }
                </p>
            }
        } else {
            html! {}
        };

        html! {
            <div style="margin-top: 1rem;">

                <p>
                    { "Game phase: " }
                    { phase_label(&state.phase) }
                    { ", Player1 joined: " } { state.player1_joined.to_string() }
                    { ", Player2 joined: " } { state.player2_joined.to_string() }
                </p>

                <p>
                    { "Current turn: " }
                    { player_id_label(&state.current_player) }
                </p>

                { winner_info }

                <div style="display: flex; gap: 2rem; flex-wrap: wrap;">

                    // ---- OWN BOARD ----
                    <div>
                        <h2>{ own_label }</h2>

                        {
                            if placement_mode {
                                // Ship placement board
                                html! {
                                    <>
                                        <p>{ "Placement mode: click cells to place your fleet (1×4, 2×3, 3×2, 4×1)." }</p>
                                        <table style="border-collapse: collapse;">
                                            <tbody>
                                            {
                                                for (0..BOARD_SIZE).map(|y| html! {
                                                    <tr>
                                                        {
                                                            for (0..BOARD_SIZE).map(|x| {
                                                                let has_ship = placement_grid[y][x];
                                                                let style = if has_ship {
                                                                    cell_style(&CellState::Ship)
                                                                } else {
                                                                    cell_style(&CellState::Empty)
                                                                };

                                                                let cb = on_own_cell_click.clone();
                                                                let onclick = Callback::from(move |_| cb.emit((x,y)));

                                                                html! {
                                                                    <td style={style} onclick={onclick}></td>
                                                                }
                                                            })
                                                        }
                                                    </tr>
                                                })
                                            }
                                            </tbody>
                                        </table>

                                        <button style="margin-top: 0.5rem;" onclick={on_confirm_ships_click.clone()}>
                                            { "Confirm ships" }
                                        </button>
                                    </>
                                }
                            } else {
                                // Normal own board view
                                html! {
                                    <table style="border-collapse: collapse;">
                                        <tbody>
                                        {
                                            for (0..BOARD_SIZE).map(|y| html! {
                                                <tr>
                                                    {
                                                        for (0..BOARD_SIZE).map(|x| {
                                                            let cell = own_board.cells[y][x].clone();
                                                            html! { <td style={cell_style(&cell)}></td> }
                                                        })
                                                    }
                                                </tr>
                                            })
                                        }
                                        </tbody>
                                    </table>
                                }
                            }
                        }
                    </div>

                    // ---- ENEMY BOARD ----
                    <div>
                        <h2>{ enemy_label }</h2>
                        <p>{ "Click a cell to fire (after both players place ships)." }</p>

                        <table style="border-collapse: collapse;">
                            <tbody>
                            {
                                for (0..BOARD_SIZE).map(|y| html! {
                                    <tr>
                                        {
                                            for (0..BOARD_SIZE).map(|x| {
                                                let cell = enemy_board.cells[y][x].clone();
                                                let cb = on_enemy_cell_click.clone();
                                                let onclick = Callback::from(move |_| cb.emit((x,y)));

                                                html! { <td style={enemy_cell_style(&cell)} onclick={onclick}></td> }
                                            })
                                        }
                                    </tr>
                                })
                            }
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>
        }
    } else {
        // While waiting for the first /state fetch
        html! { <p>{ "Loading game state..." }</p> }
    };

    // ----- MAIN UI -----
    html! {
        <div style="font-family: sans-serif; padding: 1rem;">

            <h1>{ "Battleship (Rust + Yew)" }</h1>

            // Join button
            <button onclick={on_join_click}>{ "Join game" }</button>

            {
                if !(*message).is_empty() {
                    html! { <p>{ (*message).clone() }</p> }
                } else {
                    html! {}
                }
            }

            // Show player identity
            <p>{ joined_label }</p>

            // Main game UI (boards)
            { board_view }
        </div>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
