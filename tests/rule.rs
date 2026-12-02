mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_turnstile::{DEFAULT_ERROR_MESSAGE, TurnstileConfig};
use serde_json::json;

const SITEVERIFY: &str = "challenges.cloudflare.com/turnstile/v0/siteverify";

#[laravel::test(app = common::create)]
async fn a_valid_token_passes_validation(app: Application) {
    let http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/api/contact")
        .form([
            ("name", "Oussama"),
            ("cf-turnstile-response", "XXXX.DUMMY.TOKEN.XXXX"),
        ])
        .await
        .assert_ok()
        .assert_see("Thanks, Oussama");

    http.assert_sent_count(1);
}

#[laravel::test(app = common::create)]
async fn an_invalid_token_fails_validation(app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );

    app.post("/api/contact")
        .form([
            ("name", "Oussama"),
            ("cf-turnstile-response", "invalid_input"),
        ])
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("cf-turnstile-response", DEFAULT_ERROR_MESSAGE)]);
}

#[laravel::test(app = common::create)]
async fn a_missing_token_fails_validation(app: Application) {
    let _http = client::fake().with(
        SITEVERIFY,
        json!({ "success": false, "error-codes": ["missing-input-response"] }),
    );

    app.post("/api/contact")
        .form([("name", "Oussama")])
        .await
        .assert_status(422)
        .assert_invalid(&["cf-turnstile-response"]);
}

fn custom_message() -> Application {
    common::configure()
        .with_env("TURNSTILE_ERROR_MESSAGE", "Prove you are human.")
        .create()
}

#[laravel::test(app = custom_message)]
async fn the_message_comes_from_the_environment(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/api/contact")
        .form([
            ("name", "Oussama"),
            ("cf-turnstile-response", "invalid_input"),
        ])
        .await
        .assert_invalid_messages(&[("cf-turnstile-response", "Prove you are human.")]);
}

fn changed_message() -> Application {
    common::configure()
        .with_config(|config, _| {
            config.section_mut::<TurnstileConfig>().error_message =
                "The :attribute check failed.".to_owned();
        })
        .create()
}

#[laravel::test(app = changed_message)]
async fn the_application_can_change_the_message(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": false }));

    app.post("/api/contact")
        .form([
            ("name", "Oussama"),
            ("cf-turnstile-response", "invalid_input"),
        ])
        .await
        .assert_invalid_messages(&[("cf-turnstile-response", "check failed.")]);
}

#[laravel::test(app = common::create)]
async fn other_fields_are_still_validated(app: Application) {
    let _http = client::fake().with(SITEVERIFY, json!({ "success": true }));

    app.post("/api/contact")
        .form([("cf-turnstile-response", "XXXX.DUMMY.TOKEN.XXXX")])
        .await
        .assert_invalid(&["name"]);
}
