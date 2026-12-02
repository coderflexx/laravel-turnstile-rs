#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;
use laravel::prelude::*;

use laravel::view::{View, view};
use laravel_turnstile::{TurnstileCheck, TurnstileServiceProvider};

/// Cloudflare's dummy site key that always passes.
pub const SITE_KEY: &str = "1x00000000000000000000AA";

/// Cloudflare's dummy secret key that always passes.
pub const SECRET_KEY: &str = "1x0000000000000000000000000000000AA";

#[laravel::input]
#[validate(anyone)]
pub struct Contact {
    #[validate(required, max_length(250))]
    name: String,

    #[serde(rename = "cf-turnstile-response")]
    #[validate(TurnstileCheck)]
    turnstile: Option<String>,
}

pub async fn form() -> laravel::Result<View> {
    Ok(view("form", data! {}))
}

pub async fn contact(Valid(contact): Valid<Contact>) -> String {
    format!("Thanks, {}", contact.name)
}

pub async fn manual(mut request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let response = laravel_turnstile::validate_request(&mut request).await?;

    Ok(Json(serde_json::to_value(response)?))
}

pub fn base() -> ApplicationBuilder {
    Application::configure()
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
        .with_providers(|providers| {
            providers.add(TurnstileServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/form", form);
            });
            routing.api(|route| {
                route.post("/contact", contact);
                route.post("/manual", manual);
            });
        })
}

pub fn configure() -> ApplicationBuilder {
    base().with_envs([
        ("TURNSTILE_SITE_KEY", SITE_KEY),
        ("TURNSTILE_SECRET_KEY", SECRET_KEY),
    ])
}

pub fn create() -> Application {
    configure().create()
}
