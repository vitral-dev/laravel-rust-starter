use laravel::prelude::*;

use crate::http::handlers::{board, messages, vitral_token};

pub fn routes(route: &mut Router) {
    route.get("/", board::show);
    route.post("/messages", messages::store);
    route.get("/vitral/token", vitral_token::show);

    route.fallback(async || laravel::abort(404));
}
