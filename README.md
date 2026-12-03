# Laravel Turnstile for Laravel Rust

Laravel Turnstile adds [Cloudflare Turnstile](https://developers.cloudflare.com/turnstile/) to a [Laravel Rust](https://laravel.com/rust) application. It renders the widget in your forms and checks the token it produces with Cloudflare, either through a validation rule or by calling the client yourself.

It is the Rust counterpart of the [`coderflex/laravel-turnstile`](https://github.com/coderflexx/laravel-turnstile) PHP package.

## Installation

Add the crate to your application from its GitHub release:

```bash
cargo add laravel-turnstile --git https://github.com/coderflexx/laravel-turnstile-rs --tag v0.1.0
```

The repository is private for now, so Cargo needs your GitHub access to fetch it. Run `gh auth setup-git` once, then set `net.git-fetch-with-cli = true` in `~/.cargo/config.toml` so Cargo uses those credentials.

Then register its service provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_turnstile::TurnstileServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(TurnstileServiceProvider);
    })
```

## Configuration

Create a widget in the Turnstile section of your [Cloudflare dashboard](https://developers.cloudflare.com/turnstile/get-started/#get-a-sitekey-and-secret-key), then put its keys in your `.env` file:

```dotenv
TURNSTILE_SITE_KEY=1x00000000000000000000AA
TURNSTILE_SECRET_KEY=1x0000000000000000000000000000000AA
```

The site key is public and ends up in your pages. The secret key must stay on the server.

The keys above are Cloudflare's [testing keys](https://developers.cloudflare.com/turnstile/troubleshooting/testing/), which always pass. Cloudflare also publishes keys that always fail (`2x00000000000000000000AB` and `2x0000000000000000000000000000000AA`), which help you check how your forms handle a rejected challenge.

The provider reads three variables into the `TurnstileConfig` section:

| Variable | Default | Purpose |
| --- | --- | --- |
| `TURNSTILE_SITE_KEY` | none | The site key the widget carries |
| `TURNSTILE_SECRET_KEY` | none | The secret key sent to Cloudflare |
| `TURNSTILE_ERROR_MESSAGE` | `The CAPTCHA thinks you are a robot! Please refresh and try again.` | The validation message for a rejected token |

You can also change the section in `src/app.rs`, since the application's `with_config` runs after the provider:

```rust
use laravel_turnstile::TurnstileConfig;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<TurnstileConfig>().error_message =
            "Please complete the challenge and try again.".into();
    })
```

## Usage

### The widget

With the default `minijinja` feature, the provider adds a `turnstile_widget()` function to your views. Call it inside your form:

```html
<form action="/contact" method="post">
    {{ csrf_field() }}

    <input type="text" name="name">

    {{ turnstile_widget(theme="dark", language="en-US", size="normal", callback="onSuccess", error_callback="onError") }}
    {% if error("cf-turnstile-response") %}
        <p class="error">{{ error("cf-turnstile-response") }}</p>
    {% endif %}

    <button>Send</button>
</form>
```

Every argument is optional. `theme`, `language` and `size` default to `auto`, `en-US` and `normal`. Cloudflare's [configuration reference](https://developers.cloudflare.com/turnstile/get-started/client-side-rendering/#configurations) explains each option. Pass `class="..."` to add classes, `attrs={"data-action": "contact"}` for any other attribute, and `script=false` to leave out the `<script>` tag when the page already loads it.

The widget puts its token in a hidden `cf-turnstile-response` field, so the form submits it with everything else.

The provider also shares the site key with every view as `turnstile_site_key`, for pages that write the markup themselves.

Outside MiniJinja views, for example to pass the markup to an Inertia page, build it in Rust with `Widget`:

```rust
use laravel_turnstile::Widget;

let html = Widget::new("1x00000000000000000000AA")
    .theme("dark")
    .language("fr")
    .attribute("data-action", "contact")
    .render();
```

`Widget::from_config(&config)` takes the site key from a `TurnstileConfig`.

### The validation rule

`TurnstileCheck` sends the field's token to Cloudflare and fails the field when Cloudflare rejects it. Add it to the `cf-turnstile-response` field of your input:

```rust
use laravel::prelude::*;
use laravel_turnstile::TurnstileCheck;

#[laravel::input]
#[validate(anyone)]
pub struct Contact {
    #[validate(required, max_length(250))]
    name: String,

    #[serde(rename = "cf-turnstile-response")]
    #[validate(TurnstileCheck)]
    turnstile: Option<String>,
}

pub async fn store(Valid(contact): Valid<Contact>) -> Redirect {
    // The visitor passed the challenge...

    Redirect::back()
}
```

The rule also runs when the field is missing, so a form posted without the widget fails as well. A missing, blank or oversized token (Cloudflare's tokens are at most 2048 characters) fails without a request to Cloudflare, so bots posting empty forms don't make your application call out. To replace the message for one field, chain `.message(..)`:

```rust
#[validate(TurnstileCheck.message("Please complete the challenge."))]
```

When the secret key is missing or Cloudflare can't be reached, the rule stops validation with an error, which your error handler reports as a `500`, rather than blaming the visitor.

### Checking a token yourself

`validate_request` reads `cf-turnstile-response` from the request and asks Cloudflare about it, passing the visitor's IP address along as Cloudflare recommends:

```rust
use laravel::http::Request;
use laravel::prelude::*;

pub async fn store(mut request: Request) -> laravel::Result<Redirect> {
    let response = laravel_turnstile::validate_request(&mut request).await?;

    if !response.success {
        // Inspect response.error_codes, such as "invalid-input-response"...
    }

    Ok(Redirect::back())
}
```

When you already have the token, call `laravel_turnstile::validate(Some(token))`. Handlers can also take the client the provider registers:

```rust
use laravel::container::Inject;
use laravel_turnstile::Turnstile;

pub async fn verify(turnstile: Inject<Turnstile>) -> laravel::Result<String> {
    let response = turnstile.validate(Some("token from the form")).await?;

    Ok(format!("success: {}", response.success))
}
```

The answer is a `SiteverifyResponse` with Cloudflare's fields: `success`, `error_codes`, `challenge_ts`, `hostname`, `action`, `cdata` and `metadata`. A token that Cloudflare rejects is not an error: `success` is `false`. A `TurnstileError` means the check couldn't run, because the secret key is missing, the request failed, Cloudflare answered with an error status, or its answer wasn't JSON. When Cloudflare answers with an empty body, you get a failed response with a `message` instead.

`Turnstile::new(secret)` builds a client with its own secret key, and `with_url(..)` points it somewhere other than Cloudflare's siteverify endpoint. `validate_from(token, Some(ip))` sends the visitor's IP address with the token.

## Testing your application

All requests go through `laravel::http::client`, so `client::fake()` stops them from reaching Cloudflare in your tests:

```rust
use laravel::http::client;
use laravel::testing::prelude::*;

#[laravel::test]
async fn contact_form_rejects_robots(app: Application) {
    let _http = client::fake().with(
        "challenges.cloudflare.com/turnstile/*",
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );

    app.post("/contact")
        .form([("name", "Taylor"), ("cf-turnstile-response", "invalid")])
        .await
        .assert_invalid(&["cf-turnstile-response"]);
}
```

## Differences from the PHP package

- The Blade `<x-turnstile-widget>` component is the `turnstile_widget()` template function, because Laravel Rust views use MiniJinja and have no component classes. The `Widget` builder renders the same markup from Rust.
- PHP's `vendor:publish` for the config file and views has no equivalent. Configuration comes from environment variables and `with_config`, and you can replace the markup by writing your own with the shared `turnstile_site_key`.
- The `LaravelTurnstile` facade is the `validate` and `validate_request` functions, plus the `Turnstile` client you can inject. PHP's `validate()` reads the current request implicitly. Rust has no global request, so `validate_request` takes it as an argument.
- The response is a typed `SiteverifyResponse` instead of an array, and failures are a `TurnstileError` enum instead of two exception classes.
- The validation message isn't passed through a translator, because Laravel Rust doesn't ship one. Set `TURNSTILE_ERROR_MESSAGE` to the text in your language.
- The rule runs on a missing token. The PHP rule skips an empty field unless you also add `required`. Failing the form is the safer default for a CAPTCHA.
- Missing, blank and oversized tokens are rejected locally instead of being sent to Cloudflare, and `validate_request` sends the visitor's IP address. The PHP package sends every token and no IP.
- Callbacks are left out of the markup when they are empty, instead of rendering empty `data-callback` attributes, and the script tag uses `async defer` as Cloudflare recommends.

## Example application

`examples/contact-form` is a small Laravel Rust application that uses the crate by path. It renders the widget in a form and validates submissions with `TurnstileCheck`. Its tests call Cloudflare's real siteverify endpoint with the testing secrets, one that always passes and one that always fails, so they need network access but no Cloudflare account:

```bash
cd examples/contact-form
cargo test
```

To try it in a browser, create its `.env` file and start the server, then open http://127.0.0.1:8000:

```bash
cp .env.example .env && cargo run -- key:generate
```

```bash
cargo run
```

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). Please see the [License File](LICENSE.md) for more information.
