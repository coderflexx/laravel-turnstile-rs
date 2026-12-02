//! # Laravel Turnstile
//!
//! [Cloudflare Turnstile](https://developers.cloudflare.com/turnstile/) for Laravel Rust
//! applications. The crate gives you:
//!
//! - [`TurnstileServiceProvider`], which reads the keys from the environment and wires the
//!   rest of the crate into your application.
//! - [`TurnstileCheck`], a validation rule that verifies the `cf-turnstile-response` field
//!   with Cloudflare.
//! - [`Turnstile`], a client for Cloudflare's siteverify endpoint, for when you want to check a
//!   token yourself.
//! - [`Widget`], which renders the widget markup, and the `turnstile_widget()` template
//!   function that wraps it for MiniJinja views.
//!
//! ```no_run
//! use laravel::prelude::*;
//! use laravel_turnstile::{TurnstileCheck, TurnstileServiceProvider};
//!
//! #[laravel::input]
//! #[validate(anyone)]
//! pub struct Contact {
//!     #[validate(required, max_length(250))]
//!     name: String,
//!
//!     #[serde(rename = "cf-turnstile-response")]
//!     #[validate(TurnstileCheck)]
//!     turnstile: Option<String>,
//! }
//!
//! fn main() -> std::process::ExitCode {
//!     Application::configure()
//!         .with_providers(|providers| {
//!             providers.add(TurnstileServiceProvider);
//!         })
//!         .run()
//! }
//! ```

#![warn(missing_docs)]

mod client;
mod config;
mod error;
mod provider;
mod rule;
mod widget;

pub use crate::client::{
    MAX_TOKEN_LENGTH, RESPONSE_FIELD, SITEVERIFY_URL, SiteverifyResponse, Turnstile,
    UNKNOWN_ERROR_MESSAGE, validate, validate_request,
};
pub use crate::config::{DEFAULT_ERROR_MESSAGE, TurnstileConfig};
pub use crate::error::TurnstileError;
pub use crate::provider::TurnstileServiceProvider;
pub use crate::rule::TurnstileCheck;
pub use crate::widget::{SCRIPT_URL, Widget};
