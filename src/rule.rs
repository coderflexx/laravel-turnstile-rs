use laravel::validation::{Field, RuleError, ValidationRule};

use crate::client::Turnstile;
use crate::config::TurnstileConfig;
use crate::error::TurnstileError;

/// A validation rule that asks Cloudflare whether the field holds a valid Turnstile token.
///
/// Put it on the `cf-turnstile-response` field of your input:
///
/// ```no_run
/// use laravel_turnstile::TurnstileCheck;
///
/// #[laravel::input]
/// #[validate(anyone)]
/// pub struct Register {
///     #[validate(required, email)]
///     email: String,
///
///     #[serde(rename = "cf-turnstile-response")]
///     #[validate(TurnstileCheck)]
///     turnstile: Option<String>,
/// }
/// ```
///
/// A rejected token fails the field with `TURNSTILE_ERROR_MESSAGE`. Chain `.message(..)` to
/// replace it for one field, as in `TurnstileCheck.message("Please try the challenge again.")`.
///
/// The rule also runs when the field is missing or blank, so a form submitted without the
/// widget fails too. A missing secret key or an unreachable Cloudflare stops validation and
/// reaches your error handler, rather than showing up as a field error.
#[derive(Debug, Clone, Copy, Default)]
pub struct TurnstileCheck;

impl ValidationRule for TurnstileCheck {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let token = field
            .value
            .and_then(|value| value.as_str())
            .map(str::to_owned);

        let (turnstile, message) = {
            let config = laravel::config();
            let section = config
                .get::<TurnstileConfig>()
                .ok_or(TurnstileError::NotConfigured)?;

            (
                Turnstile::from_config(section),
                section.error_message.clone(),
            )
        };

        let response = turnstile.validate(token.as_deref()).await?;

        if response.success {
            Ok(())
        } else {
            Err(field.reject(message))
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}
