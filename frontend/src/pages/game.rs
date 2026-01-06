use crate::api::*;
use crate::ui::*;
use battleship_common::*;

use uuid::Uuid;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use wasm_bindgen_futures::JsFuture;
use web_sys::{window, MessageEvent, WebSocket};
use yew::prelude::*;
use yew_router::prelude::*;

use crate::Route;

#[derive(Properties, PartialEq)]
pub struct GamePageProps {
    pub game_id_str: String,
}

//Full state synchronization with the server.
// Used for initial load and as a fallback when the local state cannot be updated incrementally.
async fn refresh_state(
    game_id: Uuid,
    game_state: UseStateHandle<Option<GameState>>,
    message: UseStateHandle<String>,
) {
    match get_state(game_id).await {
        Ok(s) => game_state.set(Some(s)),
        Err(e) => message.set(e.to_string()),
    }
}

// Applies a single WebSocket event to the local `GameState`.
// After the initial sync, the UI updates incrementally based on server-sent events (no periodic polling).
fn apply_ws_event(mut state: GameState, me: Option<PlayerId>, ev: &ServerEvent) -> GameState {
    match ev {
        ServerEvent::PlayerJoined { player } => {
            state.players[player.idx()].joined = true;
        }
        ServerEvent::ShipsPlaced { player } => {
            state.players[player.idx()].ships_placed = true;
            if state.players[0].ships_placed && state.players[1].ships_placed {
                if state.phase == Phase::WaitingForPlayers {
                    state.phase = Phase::InProgress;
                }
            }
        }
        ServerEvent::ShotResult { by, at, result } => {
            let (x, y) = (at.x as usize, at.y as usize);
            if x < BOARD_SIZE && y < BOARD_SIZE {
                let shooter = *by;
                let target = shooter.other();

                if me == Some(shooter) {
                    let cell = &mut state.players[target.idx()].board.cells[y][x];
                    match result {
                        ShotResult::Miss => *cell = CellState::Miss,
                        ShotResult::Hit | ShotResult::Sunk | ShotResult::Win => *cell = CellState::Hit,
                        _ => {}
                    }
                } else if me == Some(target) {
                    let cell = &mut state.players[target.idx()].board.cells[y][x];
                    match result {
                        ShotResult::Miss => *cell = CellState::Miss,
                        ShotResult::Hit | ShotResult::Sunk | ShotResult::Win => *cell = CellState::Hit,
                        _ => {}
                    }
                }
            }

            if matches!(result, ShotResult::Win) {
                state.phase = Phase::Finished;
                state.winner = Some(*by);
            }
        }
        ServerEvent::ShipSunk { .. } => {
        }
        ServerEvent::TurnChanged { current } => {
            state.current_player = *current;
        }
        ServerEvent::GameStarted { current } => {
            state.phase = Phase::InProgress;
            state.current_player = *current;
        }
        ServerEvent::GameOver { winner } => {
            state.phase = Phase::Finished;
            state.winner = Some(*winner);
        }
        ServerEvent::StateChanged => {}
    }

    state
}

fn game_invite_url(game_id: Uuid) -> String {
    let origin = window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_else(|| "http://127.0.0.1:8080".to_string()); // used when origin is unavailable

    format!("{}/game/{}", origin, game_id)
}

#[function_component(GamePage)]
pub fn game_page(props: &GamePageProps) -> Html {
    let navigator = use_navigator().unwrap();

    let message = use_state(|| "".to_string());
    let game_state = use_state(|| None::<GameState>);
    let joined_as = use_state(|| None::<PlayerId>);
    let placement = use_state(empty_placement);
    let hover_cell = use_state(|| None::<(usize, usize)>);

    let ship_len = use_state(|| 1usize);
    let horizontal = use_state(|| true);

    let ws_handle = use_state(|| None::<WebSocket>);

    let game_id = match Uuid::parse_str(&props.game_id_str) {
        Ok(id) => id,
        Err(_) => {
            return html! {
                <div style="
                    font-family: sans-serif;
                    padding: 2rem;
                    max-width: 1100px;
                    margin: auto;
                ">
                    <h2>{ "Invalid game id in URL" }</h2>
                    <button onclick={Callback::from(move |_| navigator.push(&Route::Lobby))}>
                        { "Back to lobby" }
                    </button>
                </div>
            };
        }
    };

    let on_copy_room_code = {
        let message = message.clone();
        Callback::from(move |_| {
            let message = message.clone();
            let code = game_id.to_string();

            spawn_local(async move {
                let Some(win) = window() else {
                    message.set("No window available".to_string());
                    return;
                };

                let clip = win.navigator().clipboard();
                match JsFuture::from(clip.write_text(&code)).await {
                    Ok(_) => message.set("Room code copied!".to_string()),
                    Err(_) => {
                        message.set("Failed to copy (clipboard blocked by browser)".to_string())
                    }
                }
            });
        })
    };

    let on_copy_invite_link = {
        let message = message.clone();
        Callback::from(move |_| {
            let message = message.clone();
            let url = game_invite_url(game_id);

            spawn_local(async move {
                let Some(win) = window() else {
                    message.set("No window available".to_string());
                    return;
                };

                let clip = win.navigator().clipboard();
                match JsFuture::from(clip.write_text(&url)).await {
                    Ok(_) => message.set("Invite link copied!".to_string()),
                    Err(_) => {
                        message.set("Failed to copy (clipboard blocked by browser)".to_string())
                    }
                }
            });
        })
    };

    // Establish and manage the authenticated WebSocket connection after joining the room.
    // The socket delivers domain events (shots, turn changes, placement) so the UI updates instantly.
    {
        let message = message.clone();
        let game_state = game_state.clone();
        let joined_as = joined_as.clone();
        let ws_handle = ws_handle.clone();

        use_effect_with((game_id, (*joined_as).clone()), move |(id, joined)| {
            let id = *id;

            let cleanup = {
                let ws_handle = ws_handle.clone();
                move || {
                    if let Some(ws) = (*ws_handle).clone() {
                        let _ = ws.close();
                    }
                    ws_handle.set(None);
                }
            };

            if joined.is_none() {
                return cleanup;
            }

            if (*ws_handle).is_some() {
                return cleanup;
            }

            let token = match load_token(id) {
                Ok(t) => t,
                Err(_) => {
                    message.set("Missing token. Join the game again.".to_string());
                    return cleanup;
                }
            };

            let url = ws_url(id, &token);

            let ws = match WebSocket::new(&url) {
                Ok(ws) => ws,
                Err(_) => {
                    message.set("Failed to open websocket".to_string());
                    return cleanup;
                }
            };

            ws.set_binary_type(web_sys::BinaryType::Arraybuffer);

            {
                let game_state = game_state.clone();
                let message = message.clone();
                let joined_as = joined_as.clone();

                let onmessage_cb =
                Closure::<dyn FnMut(MessageEvent)>::wrap(Box::new(move |e: MessageEvent| {
                    let Some(txt) = e.data().as_string() else { return; };

                    let game_state = game_state.clone();
                    let message = message.clone();
                    let joined_as = joined_as.clone();

                    spawn_local(async move {
                        if let Ok(ev) = serde_json::from_str::<ServerEvent>(&txt) {
                            match &ev {
                                ServerEvent::PlayerJoined { player } => {
                                    message.set(format!("{player:?} joined"));
                                }
                                ServerEvent::ShipsPlaced { player } => {
                                    message.set(format!("{player:?} placed ships"));
                                }
                                ServerEvent::ShotResult { by, at, result } => {
                                    message.set(format!(
                                        "{by:?} shot ({}, {}) -> {result:?}",
                                        at.x, at.y
                                    ));
                                }
                                ServerEvent::ShipSunk { by, .. } => {
                                    message.set(format!("{by:?} sunk a ship!"));
                                }
                                ServerEvent::TurnChanged { current } => {
                                    message.set(format!("Turn: {current:?}"));
                                }
                                ServerEvent::GameStarted { current } => {
                                    message.set(format!("Game started! Turn: {current:?}"));
                                }
                                ServerEvent::GameOver { winner } => {
                                    message.set(format!("Game over! Winner: {winner:?}"));
                                }
                                ServerEvent::StateChanged => {}
                            }

                            if matches!(ev, ServerEvent::StateChanged) {
                                refresh_state(id, game_state, message).await;
                            } else {
                                if let Some(mut s) = (*game_state).clone() {
                                    let me = (*joined_as).clone();
                                    s = apply_ws_event(s, me, &ev);
                                    game_state.set(Some(s));
                                } else {
                                    refresh_state(id, game_state, message).await;
                                }
                            }
                        }
                    });
                }));

                ws.set_onmessage(Some(onmessage_cb.as_ref().unchecked_ref()));
                onmessage_cb.forget();
            }

            {
                let game_state = game_state.clone();
                let message = message.clone();

                let onopen_cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                    let game_state = game_state.clone();
                    let message = message.clone();

                    spawn_local(async move {
                        refresh_state(id, game_state, message).await;
                    });
                }));

                ws.set_onopen(Some(onopen_cb.as_ref().unchecked_ref()));
                onopen_cb.forget();
            }

            {
                let message = message.clone();
                let onerror_cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                    message.set("WebSocket error (is server running?)".to_string());
                }));
                ws.set_onerror(Some(onerror_cb.as_ref().unchecked_ref()));
                onerror_cb.forget();
            }

            ws_handle.set(Some(ws));

            cleanup
        });
    }

    // JOIN GAME
    let on_join_click = {
        let message = message.clone();
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();

        Callback::from(move |_| {
            let message = message.clone();
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();

            spawn_local(async move {
                match join_game(game_id).await {
                    Ok(JoinResponse::Joined { player, .. }) => {
                        message.set(format!("Joined as {}", player_id_label(&player)));
                        joined_as.set(Some(player));
                        refresh_state(game_id, game_state, message).await;
                    }
                    Ok(JoinResponse::GameFull) => {
                        message.set("The game is already full".to_string());
                    }
                    Ok(JoinResponse::NotFound) => {
                        message.set("Room not found".to_string());
                    }
                    Err(err) => message.set(err.to_string()),
                }
            });
        })
    };

    // SHOOT ON OPPONENT BOARD
    let on_enemy_cell_click = {
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();
        let message = message.clone();

        Callback::from(move |(x, y): (usize, usize)| {
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();
            let message = message.clone();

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

            let placed = state.players[me.idx()].ships_placed;
            if !placed {
                message.set("Place your ships first and click \"Confirm ships\"".to_string());
                return;
            }

            if state.phase != Phase::InProgress {
                message.set("Game has not started yet".to_string());
                return;
            }

            let msg = message.clone();

            spawn_local(async move {
                match shoot(game_id, x as u8, y as u8).await {
                    Ok(resp) => {
                        msg.set(shot_result_label(&resp.result).to_string());
                    }
                    Err(err) => msg.set(err.to_string()),
                }
            });
        })
    };

    // PLACE SHIP CELL
    let on_own_cell_click = {
        let joined_as = joined_as.clone();
        let game_state = game_state.clone();
        let message = message.clone();
        let placement = placement.clone();
        let ship_len = ship_len.clone();
        let horizontal = horizontal.clone();

        Callback::from(move |(x, y): (usize, usize)| {
            let joined_as = joined_as.clone();
            let game_state = game_state.clone();
            let message = message.clone();
            let placement = placement.clone();
            let ship_len = ship_len.clone();
            let horizontal = horizontal.clone();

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
                message.set("Ships can only be placed before the game starts".to_string());
                return;
            }

            let placed = state.players[me.idx()].ships_placed;
            if placed {
                message.set("Your ships are already placed".to_string());
                return;
            }

            let len = (*ship_len).max(1).min(4);

            let mut coords: Vec<(usize, usize)> = Vec::new();
            for i in 0..len {
                let (cx, cy) = if *horizontal {
                    (x + i, y)
                } else {
                    (x, y + i)
                };
                if cx >= BOARD_SIZE || cy >= BOARD_SIZE {
                    break;
                }
                coords.push((cx, cy));
            }

            if coords.is_empty() {
                return;
            }

            let mut grid = (*placement).clone();
            let all_on = coords.iter().all(|(cx, cy)| grid[*cy][*cx]);
            for (cx, cy) in coords {
                grid[cy][cx] = !all_on;
            }
            placement.set(grid);
        })
    };

    let on_own_cell_hover = {
        let hover_cell = hover_cell.clone();
        Callback::from(move |pos: Option<(usize, usize)>| {
            hover_cell.set(pos);
        })
    };

    let on_rotate = {
        let horizontal = horizontal.clone();
        Callback::from(move |_| horizontal.set(!*horizontal))
    };

    // CONFIRM SHIP PLACEMENT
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

            let placed = state.players[me.idx()].ships_placed;
            if placed {
                message.set("Your ships are already placed".to_string());
                return;
            }

            let grid = (*placement).clone();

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

            spawn_local(async move {
                match place_ships(game_id, &cells).await {
                    Ok(resp) => {
                        msg.set(resp.message.clone());

                        if resp.success {
                            // Success: lock placement and reflect it in local state
                            if let Some(mut s) = (*gs).clone() {
                                s.players[me.idx()].ships_placed = true;
                                for (x, y) in cells.iter().copied() {
                                    let (x, y) = (x as usize, y as usize);
                                    if x < BOARD_SIZE && y < BOARD_SIZE {
                                        s.players[me.idx()].board.cells[y][x] = CellState::Ship;
                                    }
                                }
                                gs.set(Some(s));
                            }
                        } else {
                            // Failure: keep placement editable
                        }
                    }
                    Err(err) => msg.set(err.to_string()),
                }
            });
        })
    };

    let joined_label = if let Some(p) = (*joined_as).clone() {
        format!("You are: {}", player_id_label(&p))
    } else {
        "Not joined".to_string()
    };

    // BOARD RENDERING
    let board_view = if let Some(state) = (*game_state).clone() {
        let joined = (*joined_as).clone();

        let hover_cell_value = (*hover_cell).clone();
        let ship_len_value = (*ship_len).max(1).min(4);
        let horizontal_value = *horizontal;
        let on_own_cell_hover = on_own_cell_hover.clone();

        let (own_board, enemy_board, own_label, enemy_label) = match joined {
            Some(me) => {
                let own = state.players[me.idx()].board.clone();
                let enemy = state.players[me.other().idx()].board.clone();
                (own, enemy, "Your board", "Enemy board")
            }
            None => (
                state.players[0].board.clone(),
                state.players[1].board.clone(),
                "Player1 board",
                "Player2 board",
            ),
        };

        let placement_grid = (*placement).clone();
        let placement_mode = if let Some(me) = &joined {
            state.phase == Phase::WaitingForPlayers && !state.players[me.idx()].ships_placed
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
                    { ", Player1 joined: " } { state.players[0].joined.to_string() }
                    { ", Player2 joined: " } { state.players[1].joined.to_string() }
                </p>

                <p>
                    { "Current turn: " }
                    { player_id_label(&state.current_player) }
                </p>

                { winner_info }

                <div style="display: flex; gap: 2rem; flex-wrap: wrap;">
                    <div>
                        <h2>{ own_label }</h2>
                        {
                            if placement_mode {
                                html! {
                                    <>
                                        <p>{ "Placement mode: click to add/remove a ship segment line. Final fleet is validated by the server." }</p>
                                        <div style="display:flex; gap:0.5rem; align-items:center; flex-wrap:wrap; margin:0.5rem 0;">
                                            <span style="font-weight:600;">{ "Ship length:" }</span>
                                            {
                                                for (1..=4).map(|n| {
                                                    let ship_len = ship_len.clone();
                                                    let active = ship_len_value == n;
                                                    let onclick = Callback::from(move |_| ship_len.set(n));
                                                    let style = if active { "font-weight:700;" } else { "" };
                                                    html! { <button {onclick} style={style}>{ n }</button> }
                                                })
                                            }
                                            <button onclick={on_rotate.clone()}>
                                                { if horizontal_value { "Rotate (horizontal)" } else { "Rotate (vertical)" } }
                                            </button>
                                        </div>
                                        <table style="border-collapse: collapse;">
                                            <tbody>
                                            {
                                                for (0..BOARD_SIZE).map(|y| html! {
                                                    <tr>
                                                        {
                                                            for (0..BOARD_SIZE).map(|x| {
                                                                let has_ship = placement_grid[y][x];
                                                                let mut style = if has_ship { cell_style(&CellState::Ship).to_string() } else { cell_style(&CellState::Empty).to_string() };

                                                                if let Some((hx, hy)) = hover_cell_value {
                                                                    let in_preview = if horizontal_value {
                                                                        hy == y && x >= hx && x < hx + ship_len_value && hx + ship_len_value <= BOARD_SIZE
                                                                    } else {
                                                                        hx == x && y >= hy && y < hy + ship_len_value && hy + ship_len_value <= BOARD_SIZE
                                                                    };

                                                                    if in_preview {
                                                                        style.push_str("outline: 2px solid #444; outline-offset: -2px; box-shadow: inset 0 0 0 999px rgba(0,0,0,0.06);");
                                                                    }
                                                                }

                                                                let cb = on_own_cell_click.clone();
                                                                let onclick = Callback::from(move |_| cb.emit((x, y)));

                                                                let hover_cb = on_own_cell_hover.clone();
                                                                let onmouseover = Callback::from(move |_| hover_cb.emit(Some((x, y))));

                                                                let hover_cb = on_own_cell_hover.clone();
                                                                let onmouseout = Callback::from(move |_| hover_cb.emit(None));

                                                                html! {
                                                                    <td
                                                                        style={style}
                                                                        onclick={onclick}
                                                                        onmouseover={onmouseover}
                                                                        onmouseout={onmouseout}
                                                                    ></td>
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
                                html! { { render_board(&own_board.cells, cell_style, None) } }
                            }
                        }
                    </div>

                    <div>
                        <h2>{ enemy_label }</h2>
                        <p>{ "Click a cell to fire (after both players place ships)." }</p>
                        { render_board(&enemy_board.cells, enemy_cell_style, Some(on_enemy_cell_click.clone())) }
                    </div>
                </div>
            </div>
        }
    } else {
        html! { <p>{ "Join to load game state..." }</p> }
    };

    html! {
        <div style="
            font-family: sans-serif;
            padding: 2rem;
            max-width: 1100px;
            margin: auto;
        ">
            <style>
                {r#"
                @keyframes bs-pop { from { transform: scale(0.85); } to { transform: scale(1); } }
                @keyframes bs-fade { from { transform: scale(0.95); } to { transform: scale(1); } }
                "#}
            </style>
            <div style="display:flex; gap: 1rem; align-items:center;">
                <button onclick={Callback::from(move |_| navigator.push(&Route::Lobby))}>
                    { "Back to lobby" }
                </button>
                <h1 style="margin:0;">{ "Battleship" }</h1>
            </div>

            <div style="margin: 0.75rem 0;">
                <div style="display:flex; gap:0.5rem; align-items:center; flex-wrap:wrap;">
                    <span style="font-weight:600;">{ "Room code:" }</span>
                    <code>{ game_id.to_string() }</code>
                    <button onclick={on_copy_room_code.clone()}>{ "Copy code" }</button>
                </div>

                <div style="display:flex; gap:0.5rem; align-items:center; flex-wrap:wrap; margin-top:0.5rem;">
                    <span style="font-weight:600;">{ "Invite link:" }</span>
                    <input
                        readonly=true
                        value={game_invite_url(game_id)}
                        style="min-width: 320px; max-width: 700px; flex:1; padding:0.3rem;"
                    />
                    <button onclick={on_copy_invite_link.clone()}>{ "Copy link" }</button>
                </div>
            </div>

            <button onclick={on_join_click}>{ "Join game" }</button>

            {
                if !(*message).is_empty() {
                    html! { <p>{ (*message).clone() }</p> }
                } else {
                    html! {}
                }
            }

            <p>{ joined_label }</p>
            { board_view }
        </div>
    }
}
