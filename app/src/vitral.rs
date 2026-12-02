//! A small client for the Vitral HTTP API (`POST /api/query` and `POST /api/mutation`).
//!
//! Live queries only re-run after a Vitral mutation, so every write in this app goes through
//! [`Client::mutation`], never through Laravel models or SQL against the engine's database.

pub mod guest;

use laravel::http::client;
use laravel::time::ExactDuration;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::services::Vitral;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("VITRAL_KEY is not set")]
    MissingKey,

    #[error("could not reach Vitral: {0}")]
    Unreachable(String),

    /// The engine answered `{"status":"error"}`: invalid arguments, access, or the handler threw.
    #[error("{message}")]
    Rejected { status: u16, message: String },

    #[error("unexpected response from Vitral (HTTP {status})")]
    Protocol { status: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Query,
    Mutation,
}

impl Kind {
    fn endpoint(self) -> &'static str {
        match self {
            Kind::Query => "api/query",
            Kind::Mutation => "api/mutation",
        }
    }
}

pub struct Client {
    url: String,
    key: Option<String>,
    timeout: ExactDuration,
}

impl Client {
    pub fn new(config: &Vitral) -> Self {
        Self {
            url: config.url.clone(),
            key: config.key.clone().filter(|key| !key.is_empty()),
            timeout: config.timeout,
        }
    }

    pub async fn query(&self, path: &str, args: Value) -> Result<Value, Error> {
        self.call(Kind::Query, path, args).await
    }

    pub async fn mutation(&self, path: &str, args: Value) -> Result<Value, Error> {
        self.call(Kind::Mutation, path, args).await
    }

    async fn call(&self, kind: Kind, path: &str, args: Value) -> Result<Value, Error> {
        let key = self.key.as_deref().ok_or(Error::MissingKey)?;

        let response = client::post(endpoint_url(&self.url, kind))
            .token(key)
            .accept_json()
            .timeout(self.timeout)
            .json(request_body(path, args))
            .await
            .map_err(|error| Error::Unreachable(error.to_string()))?;

        parse_reply(response.status().as_u16(), response.text().as_ref())
    }
}

fn endpoint_url(base: &str, kind: Kind) -> String {
    format!("{}/{}", base.trim_end_matches('/'), kind.endpoint())
}

fn request_body(path: &str, args: Value) -> Value {
    json!({ "path": path, "args": args, "format": "json" })
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Reply {
    Success {
        #[serde(default)]
        value: Value,
    },
    Error {
        #[serde(rename = "errorMessage")]
        error_message: String,
    },
}

fn parse_reply(status: u16, body: &str) -> Result<Value, Error> {
    match serde_json::from_str::<Reply>(body) {
        Ok(Reply::Success { value }) if (200..300).contains(&status) => Ok(value),
        Ok(Reply::Error { error_message }) => Err(Error::Rejected {
            status,
            message: error_message,
        }),
        _ => Err(Error::Protocol { status }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_endpoint_url() {
        assert_eq!(
            endpoint_url("http://vitral:8787/", Kind::Query),
            "http://vitral:8787/api/query"
        );
        assert_eq!(
            endpoint_url("http://127.0.0.1:8787", Kind::Mutation),
            "http://127.0.0.1:8787/api/mutation"
        );
    }

    #[test]
    fn builds_the_request_body() {
        assert_eq!(
            request_body("postMessage", json!({ "text": "hi" })),
            json!({ "path": "postMessage", "args": { "text": "hi" }, "format": "json" })
        );
    }

    #[test]
    fn reads_a_success_reply() {
        let body = r#"{"status":"success","value":[{"text":"hi"}],"commit":7,"logLines":[]}"#;

        assert_eq!(parse_reply(200, body).unwrap(), json!([{ "text": "hi" }]));
    }

    #[test]
    fn reads_an_error_reply() {
        let body = r#"{"status":"error","errorMessage":"text is empty","logLines":[]}"#;

        match parse_reply(400, body) {
            Err(Error::Rejected { status, message }) => {
                assert_eq!(status, 400);
                assert_eq!(message, "text is empty");
            }
            other => panic!("expected a rejection, got {other:?}"),
        }
    }

    #[test]
    fn rejects_a_body_that_is_not_the_vitral_envelope() {
        assert!(matches!(
            parse_reply(502, "<html>Bad Gateway</html>"),
            Err(Error::Protocol { status: 502 })
        ));
        assert!(matches!(
            parse_reply(500, r#"{"status":"success","value":1}"#),
            Err(Error::Protocol { status: 500 })
        ));
    }
}
