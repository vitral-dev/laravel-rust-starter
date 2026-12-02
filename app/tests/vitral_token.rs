use laravel::testing::prelude::*;

// A throwaway P-256 key used only by the tests. It is not trusted by any engine.
const TEST_IDENTITY: &str = r#"{
    "issuer": "http://localhost/vitral-dev-guest",
    "audience": "vitral-dev",
    "privateJwk": {
        "kty": "EC", "crv": "P-256", "kid": "test",
        "x": "oSHjlorFBCm1pITv8oP95H5mybTRmX1CBe3bo_G5Fd0",
        "y": "H4PUQzI8ZkDE0C6ves2lPGqzgh9-Rb7kkjmf32gH8Z4",
        "d": "9qyWDAp5x47PXkWHeKZb29rxrPF-7pyDpIHe3EV8p84"
    }
}"#;

fn identity_path() -> String {
    let path = std::env::temp_dir().join(format!("vitral-test-identity-{}.json", std::process::id()));
    std::fs::write(&path, TEST_IDENTITY).unwrap();
    path.to_string_lossy().into_owned()
}

fn with_identity() -> Application {
    app::testing::configure()
        .with_env("VITRAL_DEV_IDENTITY", identity_path())
        .create()
}

fn without_identity() -> Application {
    app::testing::configure()
        .with_env("VITRAL_DEV_IDENTITY", "/nonexistent/dev-identity.json")
        .create()
}

#[laravel::test(app = with_identity)]
async fn issues_a_guest_jwt(app: Application) {
    app.get("/vitral/token")
        .await
        .assert_ok()
        .assert_json_path_where("token", |token: String| token.split('.').count() == 3)
        .assert_json_path_where("expiresAt", |expires_at: u64| expires_at > 0);
}

#[laravel::test(app = without_identity)]
async fn explains_a_missing_identity(app: Application) {
    app.get("/vitral/token").await.assert_status(503);
}
