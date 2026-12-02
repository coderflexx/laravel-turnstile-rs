//! These tests call Cloudflare's real siteverify endpoint with Cloudflare's published testing
//! secrets, so they need network access but no Cloudflare account.

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

const PASSING_SECRET: &str = "1x0000000000000000000000000000000AA";
const FAILING_SECRET: &str = "2x0000000000000000000000000000000AA";
const DUMMY_TOKEN: &str = "XXXX.DUMMY.TOKEN.XXXX";

fn configure(secret: &str) -> ApplicationBuilder {
    app::app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("TURNSTILE_SITE_KEY", "1x00000000000000000000AA"),
            ("TURNSTILE_SECRET_KEY", secret),
        ])
}

fn passing() -> Application {
    configure(PASSING_SECRET).create()
}

fn failing() -> Application {
    configure(FAILING_SECRET).create()
}

#[laravel::test(app = passing)]
async fn the_form_renders_the_widget(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see_html(r#"data-sitekey="1x00000000000000000000AA""#)
        .assert_see_html(r#"data-action="contact""#)
        .assert_see_html("https://challenges.cloudflare.com/turnstile/v0/api.js");
}

#[laravel::test(app = passing)]
async fn the_always_pass_secret_accepts_the_submission(app: Application) {
    app.post("/contact")
        .form([("name", "Taylor"), ("cf-turnstile-response", DUMMY_TOKEN)])
        .await
        .assert_ok()
        .assert_see("Thanks, Taylor!");
}

#[laravel::test(app = failing)]
async fn the_always_fail_secret_rejects_the_submission(app: Application) {
    app.post("/contact")
        .from("/")
        .form([("name", "Taylor"), ("cf-turnstile-response", DUMMY_TOKEN)])
        .await
        .assert_redirect_to("/")
        .assert_invalid(&["cf-turnstile-response"]);
}

#[laravel::test(app = passing)]
async fn a_submission_without_a_token_is_rejected(app: Application) {
    app.post("/contact")
        .header("accept", "application/json")
        .form([("name", "Taylor")])
        .await
        .assert_status(422)
        .assert_invalid(&["cf-turnstile-response"]);
}

#[laravel::test(app = passing)]
async fn the_client_reports_cloudflare_answers(_app: Application) {
    let passed = laravel_turnstile::Turnstile::new(PASSING_SECRET)
        .validate(Some(DUMMY_TOKEN))
        .await
        .unwrap();
    let failed = laravel_turnstile::Turnstile::new(FAILING_SECRET)
        .validate(Some(DUMMY_TOKEN))
        .await
        .unwrap();

    assert!(passed.success);
    assert!(!failed.success);
    assert_eq!(failed.error_codes, ["invalid-input-response"]);
}
