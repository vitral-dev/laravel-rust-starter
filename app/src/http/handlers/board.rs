use laravel::config::Section;
use laravel::inertia::{self, Page, props};

use crate::config::services::Vitral;

pub async fn show(vitral: Section<Vitral>) -> Page {
    inertia::render(
        "Board",
        props! {
            vitralUrl => vitral.public_url.clone(),
            maxLength => crate::http::handlers::messages::MAX_LENGTH,
        },
    )
}
