use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};

use crate::http::middleware::{catat_galat_api, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            // Percaya X-Forwarded-* hanya dari proxy tepercaya (env
            // TRUSTED_PROXIES, bawaan loopback). Wajib agar URL bertanda
            // tangan yang ditandatangani terhadap APP_URL (https publik)
            // tetap valid saat request tiba lewat tunnel/proxy lokal.
            let proxies = config
                .section::<crate::config::services::Ultiwa>()
                .trusted_proxies
                .clone();
            let proxies = if proxies.trim().is_empty() {
                "127.0.0.1,::1".to_owned()
            } else {
                proxies
            };
            if middleware.try_trust_proxies(proxies.split(',')).is_err() {
                let _ = middleware.try_trust_proxies(["127.0.0.1", "::1"]);
            }
            middleware.web(|web| {
                web.append(example_middleware);
                web.append(catat_galat_api);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
