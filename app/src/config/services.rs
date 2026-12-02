use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The Vitral engine. No `Debug`: the struct holds the server key.
#[derive(Clone, Section)]
pub struct Vitral {
    /// Engine URL as this server reaches it (`http://vitral:8787` inside Docker Compose).
    #[env("VITRAL_URL", default = "http://127.0.0.1:8787")]
    pub url: String,

    /// Server key (`vtk_…`). Only this server sends it; it never reaches the browser.
    #[env("VITRAL_KEY")]
    pub key: Option<String>,

    /// Engine URL as the browser reaches it, for the live subscription.
    #[env("VITRAL_PUBLIC_URL", default = "http://127.0.0.1:8787")]
    pub public_url: String,

    #[env("VITRAL_TIMEOUT", seconds, default = 10)]
    pub timeout: ExactDuration,

    /// Local-only ES256 key pair written by `scripts/bootstrap.sh`, used to sign guest JWTs.
    #[env("VITRAL_DEV_IDENTITY", default = "../.vitral-dev/dev-identity.json")]
    pub dev_identity: String,
}
