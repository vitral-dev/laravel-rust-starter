# Laravel Rust + Vitral starter

A small demo of [Laravel for Rust](https://laravel.com/rust/docs) (beta) with
[Vitral](https://github.com/vitral-dev/vitral) live queries: a shared message board. Post a message
in one browser tab and every open tab updates right away.

```
browser ──POST /messages──▶ Laravel Rust ──POST /api/mutation (vtk_ key)──▶ Vitral ──▶ Postgres
   ▲                                                                           │
   └──────────── WebSocket: subscribe("listMessages") with a guest JWT ◀───────┘
```

- `scenes/messages.ts`: the `messages` table, the `listMessages` query (the latest 50, **newest
  last**) and the `postMessage` mutation (1–500 characters).
- `app/`: the Laravel Rust app (Inertia + React). `app/src/vitral.rs` is a small HTTP client for
  `/api/query` and `/api/mutation`. `GET /vitral/token` issues the browser's guest JWT.
- `vendor/vitral-client/`: the Vitral JS client (MIT). It is not on npm yet, so the page compiles it
  from source.

## Quick start (Docker)

You need Docker with Compose v2, plus `bash` and `openssl` for the bootstrap script.

```bash
git clone <this repo> laravel-vitral-starter && cd laravel-vitral-starter
scripts/bootstrap.sh
docker compose up --build
```

Then open <http://127.0.0.1:8000> in two windows and post a message.

`docker compose up --build` builds the app image and pulls the Vitral engine image; it does not
compile the engine. The engine image (`ghcr.io/vitral-dev/vitral`, version 0.1.0) is pinned by digest
in `docker-compose.yml`. It is **linux/amd64 only**: on Apple Silicon / arm64, Docker runs it under
emulation, which may be slow or unreliable. The first run also compiles the app, which takes a few
minutes; later runs reuse the Docker build cache.

What `scripts/bootstrap.sh` does (safe to re-run; it never overwrites a secret):

- creates `.env` from `.env.example` and fills in `APP_KEY`, `VITRAL_ADMIN_TOKEN`,
  `VITRAL_MASTER_KEY` and your `APP_UID`/`APP_GID`;
- writes a local ES256 key pair to `.vitral-dev/dev-identity.json` (mode 0600, gitignored);
- writes its public half to `scenes/auth.config.json`, where the engine reads it.

On first `up`, the `vitral-key` service runs `vitral keys create` and keeps the `vtk_` server key in
a Docker volume for the app. You can set `VITRAL_KEY` in `.env` to use your own key instead.

Check a running stack end to end with `scripts/smoke.sh`. It posts through Laravel and then reads
the message back from Vitral with the server key and with a guest JWT.

| Service | URL | Notes |
|---|---|---|
| app | <http://127.0.0.1:8000> | `/up` is the health check |
| vitral | <http://127.0.0.1:8787> | `/health`; the browser's WebSocket |
| postgres | `127.0.0.1:54329` | databases `vitral` and `laravel`, user/password `vitral`/`vitral` (local demo only) |

Every port is bound to `127.0.0.1`. `docker compose down -v` deletes all data, including the minted
key.

## Running the app on the host

You need Rust 1.99+ and Node 22+. Keep Postgres and the engine in Docker:

```bash
scripts/bootstrap.sh
docker compose up -d --build vitral-key     # postgres, the engine, and the server key
scripts/bootstrap.sh --host                 # app/.env, with that key
cd app && npm ci && npm run dev             # http://127.0.0.1:8000
```

## Important: live updates only follow Vitral mutations

Vitral re-runs a live query only after a **Vitral mutation** touches what that query read. If you
write the same rows with Laravel's ORM, the query builder or raw SQL against Postgres, open pages
get **no** live update. That is why this demo always writes through `POST /api/mutation`
(`postMessage`) and never through a Laravel model. Laravel's own database (`laravel`) holds only
framework tables such as sessions and cache.

## Guest JWTs are for local development only

`GET /vitral/token` signs a 10-minute guest JWT with the key in `.vitral-dev/`. The issuer is
always `http://localhost/vitral-dev-guest`, so these tokens can never pass for a real provider's.
The route answers 404 when `APP_ENV=production`. Anyone who can read the private key can sign in as
anyone on that engine, so never use this key pair or `scenes/auth.config.json` outside your
machine. For a real app, use your identity provider's JWTs (any OIDC issuer) or Vitral's built-in
auth.

Access rules: both functions use `access: "user"`. That lets through any guest JWT and the
project-wide `vtk_` key. The key has no user identity, so the handlers do not require one. The
server key never reaches the browser: Laravel uses it server side only.

## Status

- **Laravel for Rust is beta** (pre-1.0, and its APIs may change). This starter is not classic
  Laravel (PHP).
- The engine runs from the published Vitral image 0.1.0, pinned by digest (linux/amd64 only).
- This is an independent community starter. It is not affiliated with or endorsed by Laravel
  Holdings Inc.

## License

MIT, see [LICENSE](LICENSE). Third-party code (the Laravel Rust skeleton and the Vitral client, both
MIT) is listed in [NOTICE](NOTICE). Contributions need a DCO sign-off, see
[CONTRIBUTING.md](CONTRIBUTING.md).
