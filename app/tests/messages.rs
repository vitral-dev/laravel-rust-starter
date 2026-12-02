use laravel::http::Method;
use laravel::http::client;
use laravel::testing::prelude::*;

fn with_vitral() -> Application {
    app::testing::configure()
        .with_env("VITRAL_URL", "http://vitral.test:8787")
        .with_env("VITRAL_KEY", "vtk_test")
        .create()
}

fn without_key() -> Application {
    app::testing::configure()
        .with_env("VITRAL_URL", "http://vitral.test:8787")
        .with_env("VITRAL_KEY", "")
        .create()
}

#[laravel::test(app = with_vitral)]
async fn posting_a_message_calls_the_vitral_mutation(app: Application) {
    let http = client::fake()
        .with(
            "vitral.test:8787/api/mutation",
            json!({ "status": "success", "value": { "id": "01J" }, "commit": 3, "logLines": [] }),
        )
        .prevent_stray_requests();

    app.post("/messages")
        .from("/")
        .form([("text", "  Hello board  ")])
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "http://vitral.test:8787/api/mutation"
            && request.has_header("authorization", "Bearer vtk_test")
            && request.data() == json!({ "path": "postMessage", "args": { "text": "Hello board" }, "format": "json" })
    });
}

#[laravel::test(app = with_vitral)]
async fn a_vitral_rejection_is_shown_on_the_text_field(app: Application) {
    let _http = client::fake().with(
        "vitral.test:8787/api/mutation",
        client::response()
            .status(400)
            .json(json!({ "status": "error", "errorMessage": "text must be 1 to 500 characters", "logLines": [] })),
    );

    app.post("/messages")
        .from("/")
        .form([("text", "hi")])
        .await
        .assert_redirect_back_with_errors(&["text"]);
}

#[laravel::test(app = with_vitral)]
async fn an_unreachable_engine_is_a_form_error_not_a_crash(app: Application) {
    let _http = client::fake().with("vitral.test:8787/*", client::failed_connection());

    app.post("/messages")
        .from("/")
        .form([("text", "hi")])
        .await
        .assert_redirect_back_with_errors(&["text"]);
}

#[laravel::test(app = with_vitral)]
async fn empty_and_long_messages_never_reach_vitral(app: Application) {
    let http = client::fake();
    let long = "x".repeat(501);

    app.post("/messages")
        .from("/")
        .form([("text", "")])
        .await
        .assert_redirect_back_with_errors(&["text"]);
    app.post("/messages")
        .from("/")
        .form([("text", long.as_str())])
        .await
        .assert_redirect_back_with_errors(&["text"]);

    http.assert_nothing_sent();
}

#[laravel::test(app = without_key)]
async fn a_missing_key_is_reported_without_calling_vitral(app: Application) {
    let http = client::fake();

    app.post("/messages")
        .from("/")
        .form([("text", "hi")])
        .await
        .assert_redirect_back_with_errors(&["text"]);

    http.assert_nothing_sent();
}
