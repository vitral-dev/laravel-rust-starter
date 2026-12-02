use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::services::Vitral;
use crate::vitral;

/// Same limit as `postMessage` in `scenes/messages.ts`, which enforces it again.
pub const MAX_LENGTH: usize = 500;

/// The board has no accounts: anyone who can open the page may post.
#[laravel::input]
#[validate(anyone)]
pub struct NewMessage {
    #[validate(required, max_length(500))]
    pub text: String,
}

/// Writes through the Vitral mutation (not Laravel's database), so open pages update live.
pub async fn store(config: Section<Vitral>, Valid(input): Valid<NewMessage>) -> laravel::Result<Redirect> {
    let args = json!({ "text": input.text.trim() });

    if let Err(error) = vitral::Client::new(&config).mutation("postMessage", args).await {
        tracing::warn!(%error, "postMessage failed");

        let message = match error {
            vitral::Error::Rejected { message, .. } => message,
            vitral::Error::MissingKey => "The server has no VITRAL_KEY configured.".to_owned(),
            _ => "Vitral is not reachable right now. Try again in a moment.".to_owned(),
        };
        invalid!(text => message);
    }

    Ok(Redirect::back())
}
