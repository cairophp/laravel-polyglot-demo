use laravel::prelude::*;

use crate::chirper::http::handlers::chirps;

pub fn routes(route: &mut Router) {
    route.get("/chirps", chirps::index);
    route.get("/chirps/{chirp}", chirps::show);
    // Added for the prototype: Rust asks the PHP app for the author's card.
    route.get("/chirps/{chirp}/card", chirps::card);
}
