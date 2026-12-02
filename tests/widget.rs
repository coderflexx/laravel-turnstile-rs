mod common;

use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn the_template_function_renders_the_widget(app: Application) {
    app.get("/form")
        .await
        .assert_ok()
        .assert_see_html(r#"class="cf-turnstile mt-4""#)
        .assert_see_html(r#"data-sitekey="1x00000000000000000000AA""#)
        .assert_see_html(r#"data-theme="dark""#)
        .assert_see_html(r#"data-language="fr""#)
        .assert_see_html(r#"data-callback="onTurnstile""#)
        .assert_see_html(r#"data-action="contact""#)
        .assert_see_html(r#"<script src="https://challenges.cloudflare.com/turnstile/v0/api.js" async defer></script>"#);
}

#[laravel::test(app = common::create)]
async fn the_site_key_is_shared_with_views(app: Application) {
    app.get("/form")
        .await
        .assert_ok()
        .assert_see_html(r#"<p class="key">1x00000000000000000000AA</p>"#);
}
