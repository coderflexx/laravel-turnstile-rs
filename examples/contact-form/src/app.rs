use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel_turnstile::TurnstileServiceProvider;

use crate::contact;

/// The application: the Turnstile provider and the contact form's two routes.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(TurnstileServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", contact::show);
                route.post("/contact", contact::store);
            });
        })
}
