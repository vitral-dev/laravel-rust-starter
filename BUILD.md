# BUILD.md: how this starter was built and verified

## How to run

```bash
scripts/bootstrap.sh            # .env secrets, .vitral-dev/dev-identity.json, scenes/auth.config.json
docker compose up --build       # first run compiles the Vitral engine from source
open http://127.0.0.1:8000
scripts/smoke.sh                # end-to-end check of the running stack
```

Startup order in Compose: `postgres` (healthy) → `vitral` (healthy, built from
`https://github.com/vitral-dev/vitral.git#main`) → `vitral-key` (one-shot `vitral keys create`,
key kept in the `vitral-secrets` volume, never printed) → `app` (`migrate --force`, then serve).

Host path (Rust 1.99+, Node 22+): `scripts/bootstrap.sh`, `docker compose up -d --build vitral-key`,
`scripts/bootstrap.sh --host`, then `cd app && npm ci && npm run dev`.

## What was tested on this box

| Check | Result |
|---|---|
| `cargo build --locked` (debug) and `cargo build --release --locked` | pass |
| `cargo test`: 8 unit tests (URL/body/error mapping in `src/vitral.rs`; ES256 signing + signature verification, local-issuer check in `src/vitral/guest.rs`) and 9 feature tests (board page props, `/up`, `POST /messages` with `client::fake()` asserting URL, Bearer header and JSON body, Vitral rejection, unreachable engine, empty/501-char text, missing key, `/vitral/token` issue and 503 without an identity) | 19 passed (including the skeleton's `/api/version` test) |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | pass |
| `npm run types:check`, `npm run check` (vite-plus lint + format), `npm run build` | pass (the vendored client bundles from source) |
| `tsc -p scenes/tsconfig.json` (scene against `vitral.d.ts`) | pass |
| Live HTTP probe: the real app (`cargo run`, local Postgres on :25432) against a throwaway Python fake of the Vitral HTTP API that verifies ES256 JWTs with the identity's public key. It ran the same steps as `scripts/smoke.sh`: `GET /` 200, XSRF cookie → `POST /messages` 302 (a forged token → 419), the text arrives trimmed via `/api/mutation`, a 501-char text → error, `/vitral/token` → JWT with the right `iss`/`aud`, a stable `sub` per session, a 600 s TTL, and the JWT accepted for `listMessages` | pass |
| SEC1 DER layout that `bootstrap.sh` slices (121 bytes; d @8, x @58, y @90) | checked on 300 keys with Python `cryptography` (same TraditionalOpenSSL/SEC1 DER as `openssl ecparam -genkey -outform DER`) |

The probe's temporary `app/.env`/`app/.env.testing` (dummy values, local probe DB) and scratch files
were deleted afterwards. No `.env` exists in the tree.

## Not tested here (known gaps)

- **Docker was not used on this box** (no daemon). `docker-compose.yml`, `docker/app.Dockerfile`,
  `docker/vitral-key.sh`, `docker/app-entrypoint.sh` and the CI `e2e` job have never been run.
  The first real check is CI or a machine with Docker.
- **No published Vitral image.** Compose builds the engine from the public repo with a git build
  context, so the first build is slow (10–60 min). `VITRAL_ENGINE_GIT` should be pinned to a tag or
  commit (`…vitral.git#<sha>`) for reproducible builds; it tracks `main` today.
- **`scripts/bootstrap.sh` and `scripts/smoke.sh` were not executed.** In this session, running
  `bash`, `openssl` and `shellcheck` needed an approval that was not available, and they were not
  run another way. The logic was reviewed and its two risky parts were checked separately: the
  DER offsets (above), and the HTTP steps (the probe). The CI `e2e` job runs both.
- **Engine behavior assumed from the docs, not observed:**
  - `vitral keys create <name>` prints a `vtk_…` key somewhere in its output (the script greps for
    it, on stdout + stderr).
  - `withIndex("by_at").order("desc").take(50)` gives the newest rows first (the scene reverses
    them to newest last).
  - The engine skips `vitral.d.ts` in `SCENES_DIR`. The engine repo ships one in its own
    `scenes/`, so this should hold. `tsconfig.json` there is ignored too.
  - The Docker image keeps the `curl`/`grep`/`sh` that the `vitral-key` service uses.
- **CI layer cache** (`.github/docker-compose.ci.yml`, `type=gha` via Buildx) is untested. Cache
  export errors are ignored. If the cache plumbing itself fails, drop the `-f` override and the two
  Buildx steps.
- **The app container runs as the host uid** (`APP_UID`/`APP_GID`, from bootstrap) so it can read
  the 0600 private key through a read-only bind mount. On Docker Desktop for macOS this is fine. If
  bootstrap ran as a different user than Compose, the app cannot read the key and `/vitral/token`
  answers 503.
- The engine's allowed origins are `http://127.0.0.1:$APP_PORT` and `http://localhost:$APP_PORT`.
  Opening the page from another host or port means re-running bootstrap and restarting `vitral`.
- `app/README.md`, `app/AGENTS.md`, `app/CLAUDE.md` and `app/.agents/` are unmodified files from the
  official skeleton. Decide whether to keep them before publishing.
- `app/src/vitral/guest.rs` and `app/tests/vitral_token.rs` hold a throwaway P-256 test key, used
  only by unit tests and trusted by no engine. A secret scanner may flag it.
- A leftover `/tmp/lrs-scratch/genkey.sh` sits outside the project (a scratch script, no secrets).
  It needs approval to delete.

## Decisions

- Writes go only through `POST /api/mutation` (`postMessage`). Laravel's database holds framework
  tables only.
- `listMessages` returns the latest 50, **newest last**.
- The browser URL of the engine is a runtime Inertia prop (`VITRAL_PUBLIC_URL`), not a build-time
  `VITE_` variable, so one Docker image works for any host URL.
- `POST /messages` is a web route (CSRF protected, Inertia form). Vitral errors become a form error
  on `text`, never a 500.
- `GET /vitral/token`: a 10-minute ES256 guest JWT, a session-stable `sub`, issuer
  `http://localhost/vitral-dev-guest`, audience `laravel-vitral-starter`, and 404 in production.
- The only new Rust deps are `ring` and `base64` (both already in the lockfile through Laravel's
  dependencies), for ES256 signing. HTTP uses `laravel::http::client` (timeouts, `client::fake()`
  in tests).
- `VITRAL_ACCESS=enforce`: both scene functions declare `access: "user"`.
