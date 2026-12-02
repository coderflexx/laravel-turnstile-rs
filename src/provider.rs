use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::client::Turnstile;
use crate::config::TurnstileConfig;

/// Registers the package with an application.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_turnstile::TurnstileServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(TurnstileServiceProvider);
/// });
/// ```
///
/// The provider:
///
/// - reads [`TurnstileConfig`] from `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` and
///   `TURNSTILE_ERROR_MESSAGE`,
/// - binds a [`Turnstile`] client, which handlers take as `Inject<Turnstile>`,
/// - shares the site key with every view as `turnstile_site_key`,
/// - and, with the `minijinja` feature, adds the `turnstile_widget()` template function.
#[derive(Debug, Clone, Copy, Default)]
pub struct TurnstileServiceProvider;

impl ServiceProvider for TurnstileServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<TurnstileConfig>().clone();

        app.singleton(|app| async move {
            Ok::<_, laravel::Error>(Turnstile::from_config(
                app.config().section::<TurnstileConfig>(),
            ))
        });

        app.views()
            .share("turnstile_site_key", config.site_key.clone());

        #[cfg(feature = "minijinja")]
        {
            let site_key = config.site_key.unwrap_or_default();

            app.views().minijinja(move |environment| {
                let site_key = site_key.clone();

                environment.add_function("turnstile_widget", move |options: template::Kwargs| {
                    template::widget_function(&site_key, &options)
                });
            });
        }
    }
}

#[cfg(feature = "minijinja")]
mod template {
    use laravel::view::minijinja::value::{Kwargs as MiniKwargs, ValueKind};
    use laravel::view::minijinja::{Error, ErrorKind, Value};

    use crate::widget::Widget;

    pub(super) type Kwargs = MiniKwargs;

    /// `{{ turnstile_widget(theme="dark", language="fr", attrs={"data-action": "login"}) }}`
    pub(super) fn widget_function(site_key: &str, options: &Kwargs) -> Result<Value, Error> {
        let mut widget = Widget::new(site_key);

        if let Some(theme) = options.get::<Option<String>>("theme")? {
            widget = widget.theme(theme);
        }
        if let Some(language) = options.get::<Option<String>>("language")? {
            widget = widget.language(language);
        }
        if let Some(size) = options.get::<Option<String>>("size")? {
            widget = widget.size(size);
        }
        if let Some(callback) = options.get::<Option<String>>("callback")? {
            widget = widget.callback(callback);
        }
        if let Some(callback) = options.get::<Option<String>>("error_callback")? {
            widget = widget.error_callback(callback);
        }
        if let Some(class) = options.get::<Option<String>>("class")? {
            widget = widget.class(class);
        }
        if options.get::<Option<bool>>("script")? == Some(false) {
            widget = widget.without_script();
        }
        if let Some(attrs) = options.get::<Option<Value>>("attrs")? {
            for key in attrs.try_iter()? {
                let value = attrs.get_item(&key)?;
                let name = key.to_string();

                widget = match value.kind() {
                    ValueKind::Undefined | ValueKind::None => widget,
                    ValueKind::Bool if value.is_true() => widget.flag(name),
                    ValueKind::Bool => widget,
                    ValueKind::Seq | ValueKind::Map | ValueKind::Iterable => {
                        return Err(Error::new(
                            ErrorKind::InvalidOperation,
                            format!(
                                "the `{name}` attribute of turnstile_widget() must be text, a number or a boolean"
                            ),
                        ));
                    }
                    _ => widget.attribute(name, value.to_string()),
                };
            }
        }

        options.assert_all_used()?;

        Ok(Value::from_safe_string(widget.render()))
    }
}
