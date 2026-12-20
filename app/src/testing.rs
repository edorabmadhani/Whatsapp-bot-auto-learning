use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_URL", "http://localhost:8000"),
            ("DB_CONNECTION", "sqlite"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WABOT_ADMIN_EMAIL", "pemilik@contoh.id"),
            ("WABOT_ADMIN_EMAILS", "lain@contoh.id, Admin2@Contoh.id"),
            ("GATEWAY_TOKEN", "token-uji-gateway"),
            ("WABOT_OAUTH_CLAUDE_CLIENT_ID", "client-uji-claude"),
            (
                "WABOT_OAUTH_CLAUDE_AUTHORIZE_URL",
                "https://oauth.contoh.id/claude/authorize",
            ),
            ("WABOT_OAUTH_CLAUDE_TOKEN_URL", "https://oauth.contoh.id/claude/token"),
            (
                "WABOT_OAUTH_CLAUDE_CHAT_URL",
                "https://oauth.contoh.id/claude/chat/completions",
            ),
            (
                "WABOT_OAUTH_CLAUDE_MESSAGES_URL",
                "https://oauth.contoh.id/claude/messages",
            ),
            ("WABOT_OAUTH_CLAUDE_SCOPES", "chat baca"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
