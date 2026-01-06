mod api;
mod ui;

mod pages {
    pub mod game;
    pub mod lobby;
}

use pages::{game::GamePage, lobby::LobbyPage};

use yew::prelude::*;
use yew_router::prelude::*;

// Frontend routes. Each game room is addressed by its UUID in the URL.
#[derive(Clone, Routable, PartialEq)]
pub enum Route {
    #[at("/")]
    Lobby,

    #[at("/game/:game_id_str")]
    Game { game_id_str: String },

    #[not_found]
    #[at("/404")]
    NotFound,
}

// Maps routes to page components.
fn switch(routes: Route) -> Html {
    match routes {
        Route::Lobby => html! { <LobbyPage /> },
        Route::Game { game_id_str } => html! { <GamePage game_id_str={game_id_str} /> },
        Route::NotFound => html! {
            <div style="font-family: sans-serif; padding: 2rem;">
                <h2>{ "404 - Not found" }</h2>
                <Link<Route> to={Route::Lobby}>{ "Back to lobby" }</Link<Route>>
            </div>
        },
    }
}

#[function_component(App)]
fn app() -> Html {
    html! {
        <BrowserRouter>
            <Switch<Route> render={switch} />
        </BrowserRouter>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
