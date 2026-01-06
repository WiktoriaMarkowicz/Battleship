use crate::api::*;
use crate::Route;

use battleship_common::RoomInfo;
use gloo_timers::callback::Interval;
use uuid::Uuid;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

// Lobby view for creating and joining games.
#[function_component(LobbyPage)]
pub fn lobby_page() -> Html {
    let navigator = use_navigator().unwrap();

    let message = use_state(|| "".to_string());
    let join_input = use_state(|| "".to_string());
    let creating = use_state(|| false);

    let rooms = use_state(|| Vec::<RoomInfo>::new());

    {
        let rooms = rooms.clone();
        let message = message.clone();

        use_effect(move || {
            let cancelled = std::rc::Rc::new(std::cell::Cell::new(false));

            {
                let rooms = rooms.clone();
                let message = message.clone();
                let cancelled = cancelled.clone();
                spawn_local(async move {
                    if cancelled.get() {
                        return;
                    }
                    match list_games().await {
                        Ok(list) => rooms.set(list),
                        Err(e) => message.set(e.to_string()),
                    }
                });
            }

            let interval = {
                let rooms = rooms.clone();
                let message = message.clone();
                let cancelled = cancelled.clone();
                Interval::new(2000, move || {
                    let rooms = rooms.clone();
                    let message = message.clone();
                    let cancelled = cancelled.clone();
                    spawn_local(async move {
                        if cancelled.get() {
                            return;
                        }
                        if let Ok(list) = list_games().await {
                            rooms.set(list);
                        } else {

                            message.set("Failed to refresh room list".to_string());
                        }
                    });
                })
            };

            move || {
                cancelled.set(true);
                drop(interval);
            }
        });
    }

    // CREATE GAME
    let on_create = {
        let navigator = navigator.clone();
        let message = message.clone();
        let creating = creating.clone();

        Callback::from(move |_| {
            if *creating {
                return;
            }

            creating.set(true);

            let navigator = navigator.clone();
            let message = message.clone();
            let creating = creating.clone();

            spawn_local(async move {
                match create_game().await {
                    Ok(id) => {
                        navigator.push(&Route::Game {
                            game_id_str: id.to_string(),
                        });
                    }
                    Err(e) => {
                        message.set(e.to_string());
                        creating.set(false);
                    }
                }
            });
        })
    };

    // JOIN GAME
    let on_join = {
        let navigator = navigator.clone();
        let join_input = join_input.clone();
        let message = message.clone();

        Callback::from(move |_| {
            let raw = (*join_input).trim().to_string();

            match Uuid::parse_str(&raw) {
                Ok(_) => {
                    navigator.push(&Route::Game { game_id_str: raw });
                }
                Err(_) => {
                    message.set("Invalid UUID format".to_string());
                }
            }
        })
    };

    html! {
        <div style="font-family:sans-serif; padding:2rem; max-width:600px; margin:auto;">
            <h1>{ "Battleship" }</h1>

            <div style="margin-bottom:2rem;">
                <button onclick={on_create} disabled={*creating}>
                    { if *creating { "Creating..." } else { "Create new game" } }
                </button>
            </div>

            <div style="margin-bottom:1rem;">
                <h3>{ "Join existing game" }</h3>

                <input
                    type="text"
                    placeholder="Paste full game UUID"
                    value={(*join_input).clone()}
                    oninput={{
                        let join_input = join_input.clone();
                        Callback::from(move |e: InputEvent| {
                            let input: web_sys::HtmlInputElement = e.target_unchecked_into();
                            join_input.set(input.value());
                        })
                    }}
                    style="width:100%; padding:0.5rem;"
                />

                <button style="margin-top:0.5rem;" onclick={on_join}>
                    { "Join game" }
                </button>
            </div>

            {
                if !message.is_empty() {
                    html! { <p style="color:red;">{ (*message).clone() }</p> }
                } else {
                    html! {}
                }
            }

            <div style="margin-top:2rem;">
                <h3>{ "Active rooms" }</h3>
                {
                    if rooms.is_empty() {
                        html! { <p style="opacity:0.8;">{ "No rooms yet. Create one!" }</p> }
                    } else {
                        html! {
                            <table style="width:100%; border-collapse: collapse;">
                                <thead>
                                    <tr>
                                        <th style="text-align:left; border-bottom:1px solid #ddd; padding:0.25rem;">{ "Room" }</th>
                                        <th style="text-align:left; border-bottom:1px solid #ddd; padding:0.25rem;">{ "Phase" }</th>
                                        <th style="text-align:left; border-bottom:1px solid #ddd; padding:0.25rem;">{ "Players" }</th>
                                        <th style="border-bottom:1px solid #ddd; padding:0.25rem;">{ "" }</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {
                                        for rooms.iter().map(|r| {
                                            let id = r.game_id.clone();
                                            let join = {
                                                let navigator = navigator.clone();
                                                Callback::from(move |_| {
                                                    navigator.push(&Route::Game { game_id_str: id.clone() });
                                                })
                                            };

                                            html! {
                                                <tr>
                                                    <td style="padding:0.25rem; font-family: monospace;">{ &r.game_id }</td>
                                                    <td style="padding:0.25rem;">{ format!("{:?}", r.phase) }</td>
                                                    <td style="padding:0.25rem;">{ format!("{} / {}", if r.p1_joined {"P1"} else {"_"}, if r.p2_joined {"P2"} else {"_"}) }</td>
                                                    <td style="padding:0.25rem; text-align:right;">
                                                        <button onclick={join}>{ "Open" }</button>
                                                    </td>
                                                </tr>
                                            }
                                        })
                                    }
                                </tbody>
                            </table>
                        }
                    }
                }
            </div>
        </div>
    }
}
