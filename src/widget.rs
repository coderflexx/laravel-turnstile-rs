use std::fmt;

use crate::config::TurnstileConfig;

/// The script that turns `cf-turnstile` elements into widgets.
pub const SCRIPT_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/api.js";

/// The Turnstile widget markup: a `div.cf-turnstile` and the script that renders it.
///
/// The options mirror Cloudflare's [widget configurations](https://developers.cloudflare.com/turnstile/get-started/client-side-rendering/#configurations).
/// Any attribute you add with [`attribute`](Self::attribute) is written as is, so
/// `attribute("data-action", "login")` sets the widget's action.
///
/// ```
/// use laravel_turnstile::Widget;
///
/// let html = Widget::new("1x00000000000000000000AA")
///     .theme("dark")
///     .language("fr")
///     .callback("onTurnstileSuccess")
///     .render();
///
/// assert!(html.contains(r#"data-sitekey="1x00000000000000000000AA""#));
/// assert!(html.contains(r#"data-theme="dark""#));
/// ```
///
/// In MiniJinja views, the service provider registers the same markup as the
/// `turnstile_widget()` function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    site_key: String,
    theme: String,
    language: String,
    size: String,
    callback: Option<String>,
    error_callback: Option<String>,
    classes: Vec<String>,
    attributes: Vec<(String, Option<String>)>,
    script: bool,
}

impl Widget {
    /// A widget for `site_key`, with Cloudflare's defaults: the `auto` theme, `en-US` and the
    /// `normal` size.
    pub fn new(site_key: impl Into<String>) -> Self {
        Self {
            site_key: site_key.into(),
            theme: "auto".to_owned(),
            language: "en-US".to_owned(),
            size: "normal".to_owned(),
            callback: None,
            error_callback: None,
            classes: Vec::new(),
            attributes: Vec::new(),
            script: true,
        }
    }

    /// A widget for the site key in `config`, or an empty site key when it isn't set.
    pub fn from_config(config: &TurnstileConfig) -> Self {
        Self::new(config.site_key.clone().unwrap_or_default())
    }

    /// The theme: `auto`, `light` or `dark`.
    #[must_use]
    pub fn theme(mut self, theme: impl Into<String>) -> Self {
        self.theme = theme.into();
        self
    }

    /// The language, such as `en-US`, `fr` or `auto`.
    #[must_use]
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    /// The size: `normal`, `flexible` or `compact`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = size.into();
        self
    }

    /// The name of a JavaScript function to call with the token once the challenge is solved.
    #[must_use]
    pub fn callback(mut self, function: impl Into<String>) -> Self {
        self.callback = Some(function.into()).filter(|function| !function.is_empty());
        self
    }

    /// The name of a JavaScript function to call when the challenge fails.
    #[must_use]
    pub fn error_callback(mut self, function: impl Into<String>) -> Self {
        self.error_callback = Some(function.into()).filter(|function| !function.is_empty());
        self
    }

    /// Adds classes after `cf-turnstile`.
    #[must_use]
    pub fn class(mut self, class: impl Into<String>) -> Self {
        let class = class.into();

        if !class.trim().is_empty() {
            self.classes.push(class.trim().to_owned());
        }

        self
    }

    /// Adds an attribute to the `div`, or replaces one of the widget's own, such as
    /// `data-theme`. Use [`class`](Self::class) to add classes.
    #[must_use]
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.set(name.into(), Some(value.into()));
        self
    }

    /// Adds an attribute without a value, such as `hidden`.
    #[must_use]
    pub fn flag(mut self, name: impl Into<String>) -> Self {
        self.set(name.into(), None);
        self
    }

    /// Leaves out the `<script>` tag, for a page that loads the script itself or renders more
    /// than one widget.
    #[must_use]
    pub fn without_script(mut self) -> Self {
        self.script = false;
        self
    }

    /// The widget's HTML, with every value escaped.
    pub fn render(&self) -> String {
        let mut class = String::from("cf-turnstile");

        for extra in &self.classes {
            class.push(' ');
            class.push_str(extra);
        }

        let defaults = [
            ("data-sitekey", Some(self.site_key.as_str())),
            ("data-callback", self.callback.as_deref()),
            ("data-error-callback", self.error_callback.as_deref()),
            ("data-theme", Some(self.theme.as_str())),
            ("data-language", Some(self.language.as_str())),
            ("data-size", Some(self.size.as_str())),
        ];

        let mut html = format!(r#"<div class="{}""#, escape(&class));

        for (name, value) in defaults {
            if self
                .attributes
                .iter()
                .any(|(custom, _)| custom.eq_ignore_ascii_case(name))
            {
                continue;
            }

            if let Some(value) = value {
                push_attribute(&mut html, name, Some(value));
            }
        }

        for (name, value) in &self.attributes {
            push_attribute(&mut html, name, value.as_deref());
        }

        html.push_str("></div>");

        if self.script {
            html.push_str(&format!(
                r#"<script src="{SCRIPT_URL}" async defer></script>"#
            ));
        }

        html
    }

    fn set(&mut self, name: String, value: Option<String>) {
        if name.eq_ignore_ascii_case("class") {
            if let Some(value) = value {
                self.classes.push(value);
            }
            return;
        }

        self.attributes
            .retain(|(existing, _)| !existing.eq_ignore_ascii_case(&name));
        self.attributes.push((name, value));
    }
}

impl fmt::Display for Widget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.render())
    }
}

fn push_attribute(html: &mut String, name: &str, value: Option<&str>) {
    // Attribute names come from code, but keep them from breaking out of the tag anyway.
    let name: String = name
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '>' | '<' | '/' | '='))
        .collect();

    if name.is_empty() {
        return;
    }

    html.push(' ');
    html.push_str(&name);

    if let Some(value) = value {
        html.push_str("=\"");
        html.push_str(&escape(value));
        html.push('"');
    }
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());

    for c in value.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(c),
        }
    }

    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_renders_the_defaults() {
        let html = Widget::new("1x00000000000000000000AA").render();

        assert_eq!(
            html,
            concat!(
                r#"<div class="cf-turnstile" data-sitekey="1x00000000000000000000AA" data-theme="auto" data-language="en-US" data-size="normal"></div>"#,
                r#"<script src="https://challenges.cloudflare.com/turnstile/v0/api.js" async defer></script>"#,
            )
        );
    }

    #[test]
    fn it_renders_every_option() {
        let html = Widget::new("key")
            .theme("dark")
            .language("fr")
            .size("compact")
            .callback("onSuccess")
            .error_callback("onError")
            .render();

        assert!(html.contains(r#"data-theme="dark""#));
        assert!(html.contains(r#"data-language="fr""#));
        assert!(html.contains(r#"data-size="compact""#));
        assert!(html.contains(r#"data-callback="onSuccess""#));
        assert!(html.contains(r#"data-error-callback="onError""#));
    }

    #[test]
    fn empty_callbacks_are_left_out() {
        let html = Widget::new("key").callback("").error_callback("").render();

        assert!(!html.contains("data-callback"));
        assert!(!html.contains("data-error-callback"));
    }

    #[test]
    fn classes_merge_and_attributes_override_the_defaults() {
        let html = Widget::new("key")
            .class("mt-4")
            .attribute("class", "mx-auto")
            .attribute("data-theme", "light")
            .attribute("data-action", "login")
            .flag("hidden")
            .without_script()
            .render();

        assert_eq!(
            html,
            r#"<div class="cf-turnstile mt-4 mx-auto" data-sitekey="key" data-language="en-US" data-size="normal" data-theme="light" data-action="login" hidden></div>"#
        );
    }

    #[test]
    fn overrides_ignore_the_attribute_name_case() {
        let html = Widget::new("key")
            .attribute("Data-Theme", "dark")
            .attribute("data-action", "a")
            .attribute("DATA-ACTION", "b")
            .render();

        assert!(!html.contains(r#"data-theme="auto""#));
        assert!(html.contains(r#"Data-Theme="dark""#));
        assert!(!html.contains(r#"data-action="a""#));
        assert!(html.contains(r#"DATA-ACTION="b""#));
    }

    #[test]
    fn values_are_escaped() {
        let html = Widget::new(r#""><script>alert(1)</script>"#)
            .attribute("onclick x", "a&b")
            .render();

        assert!(html.contains(r#"data-sitekey="&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;""#));
        assert!(html.contains(r#"onclickx="a&amp;b""#));
    }

    #[test]
    fn it_reads_the_site_key_from_config() {
        let config = TurnstileConfig {
            site_key: Some("2x00000000000000000000AB".to_owned()),
            ..TurnstileConfig::default()
        };

        assert!(
            Widget::from_config(&config)
                .to_string()
                .contains(r#"data-sitekey="2x00000000000000000000AB""#)
        );
    }
}
