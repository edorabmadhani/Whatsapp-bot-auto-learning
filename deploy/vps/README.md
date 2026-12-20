# Deploy WaBotLearning on a VPS (Docker)

One image holds the Rust backend, the built panel and the Baileys gateway.
Compose runs four containers from it: `web`, `worker`, `scheduler` and
`gateway`. They share one network namespace, so they talk over `127.0.0.1`
and only the panel port is published, on the host's loopback.

Requirements: Docker Engine with the Compose plugin, about 2 GB of RAM for
the first build (the Rust release build is the heavy part), and a domain with
a reverse proxy or tunnel that terminates HTTPS.

## 1. Configure

Run every command from the repository root.

```sh
cp app/.env.example deploy/vps/.env
```

Edit `deploy/vps/.env`:

| Variable | Value |
| --- | --- |
| `APP_ENV` | `production` |
| `APP_DEBUG` | `false` |
| `APP_URL` | `https://your-domain` |
| `APP_KEY` | generate it after the build (step 2) |
| `WABOT_ADMIN_EMAIL` | the owner's email |
| `GATEWAY_TOKEN` | a long random string, for example `openssl rand -hex 32` |
| `TRUSTED_PROXIES` | `127.0.0.1,::1,172.16.0.0/12` so the proxy's `X-Forwarded-*` headers reach the app through the Docker bridge |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI` | optional, only for Google sign-in |

Keep the default `DATABASE_URL`: the SQLite file lives in the `storage`
volume.

## 2. Build and start

```sh
docker compose -f deploy/vps/compose.yaml build
docker compose -f deploy/vps/compose.yaml run --rm --no-deps web ./wabotlearning key:generate --show
```

Put the printed key in `APP_KEY`, then start everything. `web` runs the
migrations before it serves.

```sh
docker compose -f deploy/vps/compose.yaml up -d
curl -fsS http://127.0.0.1:9010/up
```

## 3. Create the first admin

```sh
docker compose -f deploy/vps/compose.yaml exec web ./wabotlearning pengguna:buat --email you@example.com --nama "Your Name"
```

The command asks for a password (at least 8 characters), so run it from an
interactive terminal. Run it again with the same email to reset a password.

## 4. Put it behind HTTPS

Point your reverse proxy at `127.0.0.1:9010` and pass the original `Host`
header. In production the app answers `400 Bad Request` when the host does not
match `APP_URL`. A minimal nginx server block:

```nginx
location / {
    proxy_pass http://127.0.0.1:9010;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
}
```

For Google sign-in, register `https://your-domain/auth/google/callback` in
Google Cloud Console and set the same URL in `GOOGLE_REDIRECT_URI`.

## Operations

- Logs: `docker compose -f deploy/vps/compose.yaml logs -f web gateway`
- Update: `git pull`, then `docker compose -f deploy/vps/compose.yaml up -d --build`
- Emergency one-time login link for `WABOT_ADMIN_EMAIL`:
  `docker compose -f deploy/vps/compose.yaml exec web ./wabotlearning masuk:tautan`
- Data lives in two named volumes: `wabotlearning_storage` (database and
  uploads) and `wabotlearning_whatsapp` (Baileys sessions). Back both up.
  Losing `whatsapp` means scanning the QR codes again.
