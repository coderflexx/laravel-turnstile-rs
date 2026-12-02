use std::fmt;

use laravel::config::Section;

/// The message the [`TurnstileCheck`](crate::TurnstileCheck) rule shows when Cloudflare rejects
/// a token, unless `TURNSTILE_ERROR_MESSAGE` replaces it.
pub const DEFAULT_ERROR_MESSAGE: &str =
    "The CAPTCHA thinks you are a robot! Please refresh and try again.";

/// The `turnstile` configuration section, read from the environment.
///
/// Get both keys from the Turnstile page of your Cloudflare dashboard. The site key is public
/// and goes into the widget markup. The secret key stays on the server and is sent to Cloudflare
/// when a token is verified.
///
/// ```text
/// TURNSTILE_SITE_KEY=1x00000000000000000000AA
/// TURNSTILE_SECRET_KEY=1x0000000000000000000000000000000AA
/// ```
///
/// An application may change any field after the provider has read the environment:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_turnstile::TurnstileConfig;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<TurnstileConfig>().error_message = "Please prove you are human.".into();
/// });
/// ```
#[derive(Clone, Section)]
pub struct TurnstileConfig {
    /// The public site key that the widget markup carries.
    #[env("TURNSTILE_SITE_KEY")]
    pub site_key: Option<String>,

    /// The secret key sent to Cloudflare's siteverify endpoint.
    #[env("TURNSTILE_SECRET_KEY")]
    pub secret_key: Option<String>,

    /// The validation message for a token that Cloudflare rejects. It may use the
    /// `:attribute` placeholder.
    #[env(
        "TURNSTILE_ERROR_MESSAGE",
        default = "The CAPTCHA thinks you are a robot! Please refresh and try again."
    )]
    pub error_message: String,
}

/// Keeps the secret key out of logs and debug output.
impl fmt::Debug for TurnstileConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TurnstileConfig")
            .field("site_key", &self.site_key)
            .field(
                "secret_key",
                &self.secret_key.as_ref().map(|_| "[redacted]"),
            )
            .field("error_message", &self.error_message)
            .finish()
    }
}
