//! `GET /vitral/token`: a short-lived guest JWT for the browser's live subscription.
//! LOCAL/DEV ONLY (see `crate::vitral::guest`); it answers 404 when `APP_ENV=production`.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::config::Section;
use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::config::services::Vitral;
use crate::vitral::guest::{self, Identity};

const TTL_SECS: u64 = 10 * 60;
const SUBJECT_KEY: &str = "vitral_guest_subject";

pub async fn show(config: Section<Vitral>, session: Session) -> (StatusCode, Json<Value>) {
    if laravel::config().app.env.is_production() {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "not found" })));
    }

    match mint(&config, &session) {
        Ok(minted) => (
            StatusCode::OK,
            Json(json!({ "token": minted.token, "expiresAt": minted.expires_at })),
        ),
        Err(error) => {
            tracing::error!(%error, "could not issue a Vitral guest token");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": "The guest identity is not set up. Run scripts/bootstrap.sh." })),
            )
        }
    }
}

fn mint(config: &Vitral, session: &Session) -> Result<guest::GuestToken, guest::Error> {
    let identity = Identity::load(&config.dev_identity)?;

    // One guest identity per browser session, so a page keeps the same `sub` across refreshes.
    let subject = match session.get::<String>(SUBJECT_KEY) {
        Some(subject) => subject,
        None => {
            let subject = guest::new_subject()?;
            session.put(SUBJECT_KEY, subject.clone());
            subject
        }
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();

    identity.sign(&subject, now, TTL_SECS)
}
