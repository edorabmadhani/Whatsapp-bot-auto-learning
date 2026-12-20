# WaBotLearning

[![Sponsor](https://img.shields.io/badge/Sponsor-%23EA4AA8?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/edorabmadhani)
[![CI](https://github.com/edorabmadhani/Whatsapp-bot-auto-learning/actions/workflows/ci.yml/badge.svg)](https://github.com/edorabmadhani/Whatsapp-bot-auto-learning/actions/workflows/ci.yml)

A self-hosted WhatsApp bot that learns your business. It puts an official number
(WhatsApp Cloud API through [Kirim](https://kirim.ozolab.id)) and unofficial numbers
(Baileys) behind one panel, answers customers from an answer bank and your own
documents, falls back to AI, and gets better as you correct it.

One installation serves one owner. There is no sign-up, no billing and no tenant
separation: whoever runs it owns all the data.

![Dashboard](docs/screenshots/dashboard.png)

## Features

- **Official and unofficial numbers together.** Kirim / Cloud API numbers (24-hour
  window, message templates) and Baileys numbers (QR or pairing code, per-number
  status, slow retry) in one list. A number can serve one or several businesses.
- **One inbox.** Conversations from every number and channel, with replies sent
  from the panel after a confirmation.
- **Tiered auto-reply, per number.**
  1. Handoff and sensitive keywords go to a human, and the owner is notified on
     WhatsApp.
  2. A confident answer-bank match (synonyms and unit matching included) returns
     the stored answer, with live placeholders filled from your data sources.
  3. Anything else goes to AI, grounded in your uploaded documents (full-text
     search) and the business persona.
- **It learns.** Unanswered questions, corrections and document facts become
  proposals for the answer bank and synonym list. Nothing changes until you
  approve it.
- **Training and exams.** A trainee bot answers practice questions and a judge bot
  grades them. Sessions can run on a 24-hour schedule.
- **Groups (unofficial).** Record selected groups and schedule a daily report. The
  report goes to the owner's WhatsApp as a draft and is posted only after approval.
- **Any AI provider.** Any OpenAI-compatible API key, set from the panel. Separate
  AI functions for replies, trainee, judge and reports.
- **MCP server.** `POST /mcp` with OAuth 2.1 (dynamic client registration) or
  static tokens, 99 tools covering every panel feature, an audit trail of every
  call, and customer numbers masked. See [docs/MCP.md](docs/MCP.md).
- **Sign-in.** Email and password by default. Google sign-in is optional.

> [!WARNING]
> The unofficial channel uses [Baileys](https://github.com/WhiskeySockets/Baileys),
> a reverse-engineered WhatsApp Web client. It is not affiliated with or endorsed by
> WhatsApp, it breaks the WhatsApp Terms of Service, and numbers connected through
> it can be banned. Use a number you can afford to lose, avoid bulk messaging, and
> prefer the official channel for anything important.

## Screenshots

The screenshots use demo data.

| Dashboard | Conversations |
| --- | --- |
| ![Dashboard](docs/screenshots/dashboard.png) | ![Conversations](docs/screenshots/percakapan.png) |

| Numbers | Answer bank |
| --- | --- |
| ![Numbers](docs/screenshots/nomor.png) | ![Answer bank](docs/screenshots/bank.png) |

| Reports | Businesses |
| --- | --- |
| ![Reports](docs/screenshots/report.png) | ![Businesses](docs/screenshots/usaha.png) |

| Training & exams | Message templates |
| --- | --- |
| ![Training](docs/screenshots/latihan.png) | ![Templates](docs/screenshots/template.png) |

## Architecture

```
WhatsApp (official)   -- Kirim / Cloud API webhook --+
                                                     +--> app/ (Rust) <--> panel/ (browser)
WhatsApp (unofficial) -- Baileys --> gateway/ -------+
```

- **`app/`**: Rust backend on [Laravel for Rust](https://laravel.com/rust).
  Panel API, webhooks, the auto-reply pipeline, AI functions, the MCP server, the
  queue and the scheduler. A single binary with embedded migrations and SQLite.
- **`panel/`**: React 19 + TypeScript + TanStack Router. It builds into
  `app/public/`, and it also runs with no backend on mock data
  (`VITE_DATA_DRIVER=mock`).
- **`gateway/`**: Node.js + Baileys. It keeps one session per unofficial number,
  listens on `127.0.0.1` only, and shares a token with the backend.

The UI is in Indonesian.

## Quick start (local)

Requires Rust 1.99+, Node 20+ and pnpm 9.

```sh
cp app/.env.example app/.env          # set WABOT_ADMIN_EMAIL and GATEWAY_TOKEN
cd panel && pnpm install && pnpm build && cd ..
cd app
cargo run -- key:generate
cargo run -- migrate
cargo run -- pengguna:buat --email you@example.com   # asks for a password
cargo run                             # http://localhost:8000
```

Run `cargo run -- queue:work` and `cargo run -- schedule:work` in two more
terminals for background jobs and scheduled reports.

For unofficial numbers, start the gateway with the same token:

```sh
cd gateway && npm install
GATEWAY_TOKEN=<same token> PANEL_INTERNAL_URL=http://127.0.0.1:8000 npm start
```

For the official channel, create a Kirim API key and add it under
**Pengaturan**. The numbers then appear on the **Nomor** page.

## Configuration

The full list is in [`app/.env.example`](app/.env.example).

| Variable | Purpose |
| --- | --- |
| `APP_KEY` | Encryption key. Generate it with `key:generate`. |
| `APP_URL` | Public URL, used for links, webhooks and the OAuth callback. |
| `WABOT_ADMIN_EMAIL` / `WABOT_ADMIN_EMAILS` | Owner emails: the only ones allowed to create an account through Google, and the target of the emergency `masuk:tautan` link. |
| `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET` / `GOOGLE_REDIRECT_URI` | Optional Google sign-in. |
| `KIRIM_API_URL` | Kirim API base URL for the official channel. |
| `GATEWAY_URL` / `GATEWAY_TOKEN` | Where the Baileys gateway listens, and the shared token. |
| `TRUSTED_PROXIES` | Proxies whose `X-Forwarded-*` headers are trusted. |
| `DATABASE_URL` | SQLite under `app/storage/app/` by default. |

AI providers, numbers and business settings are managed from the panel.

## Deploy

Use Docker Compose on a single VPS. It builds everything from source into one
image:

```sh
cp app/.env.example deploy/vps/.env   # then fill it in
docker compose -f deploy/vps/compose.yaml up -d --build
```

[`deploy/vps/README.md`](deploy/vps/README.md) has the full runbook: the app key,
the first admin, HTTPS, backups and updates.

## Tests

- Backend: `cd app && cargo test`
- Panel: `cd panel && pnpm test && pnpm typecheck`
- Gateway: `cd gateway && npm test`

CI runs all three on every push and pull request.

## Contributing and collaboration

Issues and pull requests are welcome. I work on applied AI research. For a
custom deployment or integration, I work on a Result-as-a-Service basis:

- Edo Rabmadhani: edo.rabmadhani@gmail.com · +62 813-3348-9098

If the project is useful to you, you can
**[sponsor it on GitHub](https://github.com/sponsors/edorabmadhani)**.

## License

[MIT](LICENSE) © 2026 Edo Rabmadhani. The application skeleton in `app/` comes
from the Laravel for Rust starter kit, MIT-licensed by Laravel Holdings Inc.
([`app/LICENSE.md`](app/LICENSE.md)).
