use laravel::prelude::*;
use laravel::view::{View, view};
use laravel_turnstile::TurnstileCheck;

/// The form a visitor fills in.
#[laravel::input]
#[validate(anyone)]
pub struct Contact {
    #[validate(required, max_length(250))]
    name: String,

    #[serde(rename = "cf-turnstile-response")]
    #[validate(TurnstileCheck)]
    turnstile: Option<String>,
}

/// `GET /`: the contact form with the Turnstile widget.
pub async fn show() -> View {
    view("contact", data! {})
}

/// `POST /contact`: validates the form, including the Turnstile token.
pub async fn store(Valid(contact): Valid<Contact>) -> String {
    format!("Thanks, {}! You passed the challenge.", contact.name)
}
