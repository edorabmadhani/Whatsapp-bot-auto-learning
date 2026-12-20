# WaBotLearning

[![Sponsor](https://img.shields.io/badge/Sponsor-%23EA4AA8?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/edorabmadhani)
[![CI](https://github.com/edorabmadhani/Whatsapp-bot-auto-learning/actions/workflows/ci.yml/badge.svg)](https://github.com/edorabmadhani/Whatsapp-bot-auto-learning/actions/workflows/ci.yml)

One WhatsApp panel for small businesses — replaces a separate official account
(via Kirim / WhatsApp Cloud API) and an unofficial one (via Baileys) with a single
login, a single panel, and a single binary.

![Panel](docs/screenshot-panel.png)

## Features

- **Mixed numbers.** Official (Cloud API, 24-hour window + templates) and unofficial
  (Baileys gateway: QR/pairing, per-number status, slow retry) in one inbox.
- **Conversations.** Merged 1-on-1 view across all numbers and channels; reply from
  the panel with confirmation.
- **Auto-reply per number.** Handoff keywords go to a human; questions matching the
  answer bank (≥80%) get the stored answer with live placeholders from the business
  data sources; everything else goes to AI. Providers: any OpenAI-compatible API key
  plus subscription OAuth presets, with separate functions for reply, trainee, judge,
  and report.
- **Training & exams.** Trainee bot vs. judge bot; corrections become answer-bank
  proposals.
- **Groups (unofficial).** Record selected groups and schedule daily reports. A report
  is sent as a **draft to the owner's WhatsApp** and only posted after approval in the
  panel or through an owner MCP token, with reason and audit trail.
- **Dashboard.** Today's counters (WIB), status of every number, pending reports.
- **MCP server** (`POST /mcp`). 18 tools (10 read + 8 write), tokens issued from the
  panel (SHA-256 hashed, read or read+write scope), every call recorded in `jejak_mcp`,
  customer numbers masked.

## Quick start

Requires Rust 1.99+ (nightly), Node 24+, and pnpm.

```sh
cp app/.env.example app/.env          # fill APP_KEY, WABOT_SUPERADMIN_EMAIL,
                                      # GOOGLE_CLIENT_ID/SECRET
cd panel && pnpm install && pnpm build   # builds into app/public/
cd ../app && cargo run -- migrate
cargo run                              # serve on http://localhost:8000
```

The unofficial channel needs the Baileys gateway: `cd gateway && npm install && npm start`.
Register `https://<domain>/auth/google/callback` as the Google OAuth callback.

## Build & test

- Backend: `cd app && cargo test`
- Panel: `cd panel && pnpm test && pnpm build` (output to `app/public/`)
- Gateway: `cd gateway && npm test`

CI runs `cargo test`, the panel tests and build, and the gateway tests on every push.

## Docs

- [docs/MCP.md](docs/MCP.md) — MCP server tools and tokens
- [docs/DESAIN-PENGETAHUAN-SINONIM.md](docs/DESAIN-PENGETAHUAN-SINONIM.md) — knowledge and synonym design
- [panel/docs/ARSITEKTUR.md](panel/docs/ARSITEKTUR.md) · [panel/docs/PANDUAN.md](panel/docs/PANDUAN.md) — panel architecture and guide
- [deploy/vps/README.md](deploy/vps/README.md) — Docker deploy on a VPS
- [deploy/Dockerfile](deploy/Dockerfile) · [deploy/vps/compose.yaml](deploy/vps/compose.yaml)
