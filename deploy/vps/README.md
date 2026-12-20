# Pasang WaBotLearning di VPS (Docker)

1. Build tarball di mesin build: `scripts/build-linux.sh` → `dist/wabotlearning-linux-x86_64.tar.gz`.
2. Salin repo ke VPS, buat `deploy/vps/.env` dari `app/.env.example` (isi APP_KEY,
   WABOT_SUPERADMIN_EMAIL, GOOGLE_CLIENT_ID/SECRET, APP_URL domain VPS).
3. `mkdir -p deploy/vps/data`
4. `docker compose -f deploy/vps/compose.yaml up -d --build`
5. Cek: `curl http://127.0.0.1:9010/up` → 200. nginx host meneruskan domain ke 127.0.0.1:9010.
6. Callback Google yang didaftarkan: `https://<domain>/auth/google/callback`.
