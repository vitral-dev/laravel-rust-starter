use laravel::testing::prelude::*;

fn with_public_url() -> Application {
    app::testing::configure()
        .with_env("VITRAL_PUBLIC_URL", "http://127.0.0.1:8787")
        .create()
}

#[laravel::test(app = with_public_url)]
async fn the_board_renders_with_the_browser_vitral_url(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .equals("vitralUrl", "http://127.0.0.1:8787")
        .equals("maxLength", 500);
}

#[laravel::test]
async fn the_health_route_still_answers(app: Application) {
    app.get("/up").await.assert_ok();
}
