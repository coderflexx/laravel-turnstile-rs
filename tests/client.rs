mod common;

use laravel::http::{Method, client};
use laravel::testing::prelude::*;
use laravel_turnstile::{
    MAX_TOKEN_LENGTH, SITEVERIFY_URL, SiteverifyResponse, Turnstile, TurnstileError,
    UNKNOWN_ERROR_MESSAGE,
};
use serde_json::json;

const SITEVERIFY: &str = "challenges.cloudflare.com/turnstile/v0/siteverify";

#[laravel::test(app = common::create)]
async fn a_valid_token_passes(_app: Application) {
    let http = client::fake()
        .with(
            SITEVERIFY,
            json!({
                "success": true,
                "error-codes": [],
                "challenge_ts": "2026-12-03T10:00:00.000Z",
                "hostname": "example.com",
                "action": "login",
                "cdata": "session-1",
            }),
        )
        .prevent_stray_requests();

    let response = laravel_turnstile::validate(Some("XXXX.DUMMY.TOKEN.XXXX"))
        .await
        .unwrap();

    assert!(response.success);
    assert!(response.error_codes.is_empty());
    assert_eq!(response.hostname.as_deref(), Some("example.com"));
    assert_eq!(response.action.as_deref(), Some("login"));
    assert_eq!(response.cdata.as_deref(), Some("session-1"));

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == SITEVERIFY_URL
            && request.data()["secret"] == common::SECRET_KEY
            && request.data()["response"] == "XXXX.DUMMY.TOKEN.XXXX"
    });
    http.assert_sent_count(1);
}

#[laravel::test(app = common::create)]
async fn an_invalid_token_fails_with_error_codes(_app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );

    let response = laravel_turnstile::validate(Some("invalid_input"))
        .await
        .unwrap();

    assert!(!response.success);
    assert_eq!(response.error_codes, ["invalid-input-response"]);
}

#[laravel::test(app = common::create)]
async fn a_missing_or_blank_token_is_rejected_without_a_request(_app: Application) {
    let http = client::fake();

    for token in [None, Some(""), Some("   ")] {
        let response = laravel_turnstile::validate(token).await.unwrap();

        assert!(!response.success);
        assert_eq!(response.error_codes, ["missing-input-response"]);
    }

    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn an_oversized_token_is_rejected_without_a_request(_app: Application) {
    let http = client::fake();
    let token = "x".repeat(MAX_TOKEN_LENGTH + 1);

    let response = laravel_turnstile::validate(Some(&token)).await.unwrap();

    assert!(!response.success);
    assert_eq!(response.error_codes, ["invalid-input-response"]);
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn the_remote_ip_is_sent_when_known(_app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));
    let turnstile = Turnstile::new(common::SECRET_KEY);

    turnstile
        .validate_from(Some("token"), Some("203.0.113.5".parse().unwrap()))
        .await
        .unwrap();
    turnstile
        .validate_from(Some("token"), Some("0.0.0.0".parse().unwrap()))
        .await
        .unwrap();

    http.assert_sent(|request| request.data()["remoteip"] == "203.0.113.5");
    http.assert_sent(|request| request.data().get("remoteip").is_none());
}

#[laravel::test(app = common::create)]
async fn an_empty_answer_is_an_unknown_failure(_app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({}));

    let response = laravel_turnstile::validate(Some("token")).await.unwrap();

    assert_eq!(response, SiteverifyResponse::unknown());
    assert_eq!(response.message.as_deref(), Some(UNKNOWN_ERROR_MESSAGE));
}

#[laravel::test(app = common::create)]
async fn an_error_status_is_an_error(_app: Application) {
    let _http = client::fake().with(SITEVERIFY, 500);

    let error = laravel_turnstile::validate(Some("token"))
        .await
        .unwrap_err();

    assert!(matches!(error, TurnstileError::UnexpectedStatus(500)));
}

#[laravel::test(app = common::create)]
async fn a_failed_connection_is_an_error(_app: Application) {
    let _http = client::fake().with(SITEVERIFY, client::failed_connection());

    let error = laravel_turnstile::validate(Some("token"))
        .await
        .unwrap_err();

    assert!(matches!(error, TurnstileError::Connection(_)));
}

#[laravel::test(app = common::create)]
async fn an_answer_that_is_not_json_is_an_error(_app: Application) {
    let _http = client::fake().with(SITEVERIFY, "<html>Bad gateway</html>");

    let error = laravel_turnstile::validate(Some("token"))
        .await
        .unwrap_err();

    assert!(matches!(error, TurnstileError::InvalidResponse(_)));
}

fn without_keys() -> Application {
    // Blank, so a TURNSTILE_SECRET_KEY exported in the shell can't leak into the test.
    common::base()
        .with_envs([("TURNSTILE_SITE_KEY", ""), ("TURNSTILE_SECRET_KEY", "")])
        .create()
}

#[laravel::test(app = without_keys)]
async fn a_missing_secret_key_is_an_error(_app: Application) {
    let http = client::fake();

    let error = laravel_turnstile::validate(Some("token"))
        .await
        .unwrap_err();

    assert!(matches!(error, TurnstileError::MissingSecretKey));
    assert_eq!(error.to_string(), "Turnstile secret key is not defined.");
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn a_client_can_use_its_own_key_and_url(_app: Application) {
    let http = client::fake().with("turnstile.test/verify", json!({ "success": true }));

    let turnstile = Turnstile::new("2x0000000000000000000000000000000AA")
        .with_url("https://turnstile.test/verify");
    let response = turnstile.validate(Some("token")).await.unwrap();

    assert!(response.success);
    assert_eq!(turnstile.url(), "https://turnstile.test/verify");
    assert!(!format!("{turnstile:?}").contains("2x0000"));
    http.assert_sent(|request| request.data()["secret"] == "2x0000000000000000000000000000000AA");
}

#[laravel::test(app = common::create)]
async fn a_handler_can_validate_the_request(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/api/manual")
        .form([("cf-turnstile-response", "XXXX.DUMMY.TOKEN.XXXX")])
        .await
        .assert_ok()
        .assert_json_path("success", true);

    http.assert_sent(|request| request.data()["response"] == "XXXX.DUMMY.TOKEN.XXXX");
}
