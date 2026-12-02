use laravel::errors::Status;
use laravel::http::client;

/// Why a token couldn't be verified.
///
/// These are failures to run the check, not a rejected token: a token that Cloudflare rejects
/// gives an `Ok` [`SiteverifyResponse`](crate::SiteverifyResponse) whose `success` is `false`.
/// Each variant responds with `500` when a handler returns it.
#[derive(Debug, thiserror::Error, Status)]
pub enum TurnstileError {
    /// `TURNSTILE_SECRET_KEY` isn't set.
    #[status(500)]
    #[error("Turnstile secret key is not defined.")]
    MissingSecretKey,

    /// The application doesn't register [`TurnstileServiceProvider`](crate::TurnstileServiceProvider),
    /// so there is no `turnstile` configuration to read.
    #[status(500)]
    #[error(
        "The Turnstile configuration is missing. Register `TurnstileServiceProvider` in `src/app.rs`."
    )]
    NotConfigured,

    /// The request to Cloudflare couldn't be sent, or it timed out.
    #[status(500)]
    #[error("An unknown error occurred, please refresh the page and try again.")]
    Connection(#[source] client::Error),

    /// Cloudflare answered with a status other than 2xx.
    #[status(500)]
    #[error(
        "An unknown error occurred, please refresh the page and try again. Cloudflare answered with status {0}."
    )]
    UnexpectedStatus(u16),

    /// Cloudflare's answer isn't the JSON object siteverify documents.
    #[status(500)]
    #[error("Cloudflare's siteverify answer couldn't be read.")]
    InvalidResponse(#[source] serde_json::Error),
}
