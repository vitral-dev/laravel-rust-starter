#!/usr/bin/env bash
# Prepares a fresh checkout for `docker compose up`. Safe to re-run: it never overwrites a secret.
#
#   scripts/bootstrap.sh          .env (from .env.example) with APP_KEY, VITRAL_ADMIN_TOKEN,
#                                 VITRAL_MASTER_KEY, APP_UID/APP_GID filled in when empty;
#                                 .vitral-dev/dev-identity.json (local guest-JWT key pair, 0600);
#                                 scenes/auth.config.json (its public half, for the engine)
#   scripts/bootstrap.sh --host   also app/.env, to run the app on the host against the compose
#                                 engine (`docker compose up -d vitral-key` first, so a key exists)
#
# Needs: bash, openssl, awk, od. Never prints secret values.
set -euo pipefail

cd "$(dirname "$0")/.."
umask 077

ISSUER="http://localhost/vitral-dev-guest"
AUDIENCE="laravel-vitral-starter"
ENV_FILE=.env
IDENTITY_FILE=.vitral-dev/dev-identity.json
AUTH_CONFIG=scenes/auth.config.json

say() { printf 'bootstrap: %s\n' "$*"; }
die() { printf 'bootstrap: %s\n' "$*" >&2; exit 1; }

command -v openssl > /dev/null || die "openssl is required"

host=false
for arg in "$@"; do
  case "$arg" in
    --host) host=true ;;
    -h | --help) sed -n '2,12p' "$0"; exit 0 ;;
    *) die "unknown argument: $arg" ;;
  esac
done

# --- .env helpers -----------------------------------------------------------------------------

# The value of KEY in FILE (empty if missing), with surrounding quotes removed.
env_get() {
  awk -v key="$2" 'index($0, key "=") == 1 { v = substr($0, length(key) + 2); gsub(/^["'\'']|["'\'']$/, "", v); print v; exit }' "$1"
}

# Sets KEY=VALUE in FILE only when KEY is missing or empty. Prints nothing about the value.
env_fill() {
  local file=$1 key=$2 value=$3
  if [ -n "$(env_get "$file" "$key")" ]; then
    say "kept $key in $file"
    return
  fi
  if grep -q "^$key=" "$file"; then
    awk -v key="$key" -v value="$value" \
      'index($0, key "=") == 1 && !done { print key "=" value; done = 1; next } { print }' \
      "$file" > "$file.tmp"
    mv "$file.tmp" "$file"
  else
    printf '%s=%s\n' "$key" "$value" >> "$file"
  fi
  say "set $key in $file"
}

app_key() { printf 'base64:%s' "$(openssl rand -base64 32)"; }

# --- .env -------------------------------------------------------------------------------------

if [ ! -f "$ENV_FILE" ]; then
  cp .env.example "$ENV_FILE"
  chmod 600 "$ENV_FILE"
  say "created $ENV_FILE from .env.example"
fi
env_fill "$ENV_FILE" APP_KEY "$(app_key)"
env_fill "$ENV_FILE" VITRAL_ADMIN_TOKEN "$(openssl rand -hex 24)"
env_fill "$ENV_FILE" VITRAL_MASTER_KEY "$(openssl rand -hex 32)"
env_fill "$ENV_FILE" APP_UID "$(id -u)"
env_fill "$ENV_FILE" APP_GID "$(id -g)"

# --- guest identity (LOCAL ONLY) --------------------------------------------------------------

# base64url of LENGTH bytes of FILE starting at 1-based byte OFFSET.
b64url_slice() { tail -c +"$2" "$1" | head -c "$3" | openssl base64 -A | tr '+/' '-_' | tr -d '='; }

json_field() { grep -o "\"$2\": *\"[^\"]*\"" "$1" | head -n 1 | sed 's/.*: *"\(.*\)"/\1/'; }

if [ -f "$IDENTITY_FILE" ]; then
  say "kept the guest key pair in $IDENTITY_FILE"
else
  mkdir -p "$(dirname "$IDENTITY_FILE")"
  chmod 700 "$(dirname "$IDENTITY_FILE")"
  der=$(mktemp)
  trap 'rm -f "$der"' EXIT
  openssl ecparam -name prime256v1 -genkey -noout -outform DER -out "$der" 2> /dev/null
  # SEC1 ECPrivateKey for P-256 with the named curve and the public key: 121 bytes, d at byte 8,
  # the uncompressed point (0x04 || x || y) at byte 57.
  size=$(wc -c < "$der" | tr -d ' ')
  header=$(head -c 7 "$der" | od -An -tx1 | tr -d ' \n')
  point=$(tail -c +57 "$der" | head -c 1 | od -An -tx1 | tr -d ' \n')
  [ "$size" = 121 ] && [ "$header" = 30770201010420 ] && [ "$point" = 04 ] \
    || die "unexpected EC key layout from openssl ($size bytes); try OpenSSL 1.1 or newer"
  kid="dev-$(date +%s)"
  cat > "$IDENTITY_FILE" << EOF
{
  "issuer": "$ISSUER",
  "audience": "$AUDIENCE",
  "privateJwk": {
    "kty": "EC",
    "crv": "P-256",
    "kid": "$kid",
    "x": "$(b64url_slice "$der" 58 32)",
    "y": "$(b64url_slice "$der" 90 32)",
    "d": "$(b64url_slice "$der" 8 32)"
  }
}
EOF
  chmod 600 "$IDENTITY_FILE"
  rm -f "$der"
  say "wrote $IDENTITY_FILE (private key, local only, mode 0600)"
fi

# The engine reads auth.config.json from SCENES_DIR (./scenes is mounted at /app/scenes).
app_port=$(env_get "$ENV_FILE" APP_PORT)
app_port=${app_port:-8000}
umask 022
cat > "$AUTH_CONFIG" << EOF
{
  "providers": [
    {
      "issuer": "$(json_field "$IDENTITY_FILE" issuer)",
      "applicationID": "$(json_field "$IDENTITY_FILE" audience)",
      "jwksJson": {
        "keys": [
          {
            "kty": "EC",
            "crv": "P-256",
            "kid": "$(json_field "$IDENTITY_FILE" kid)",
            "x": "$(json_field "$IDENTITY_FILE" x)",
            "y": "$(json_field "$IDENTITY_FILE" y)",
            "use": "sig",
            "alg": "ES256"
          }
        ]
      }
    }
  ],
  "allowedOrigins": ["http://127.0.0.1:$app_port", "http://localhost:$app_port"]
}
EOF
umask 077
say "wrote $AUTH_CONFIG (public key; origins http://127.0.0.1:$app_port, http://localhost:$app_port)"

# --- app/.env for the host path (optional) ----------------------------------------------------

if [ "$host" = true ]; then
  if [ ! -f app/.env ]; then
    cp app/.env.example app/.env
    chmod 600 app/.env
    say "created app/.env from app/.env.example"
  fi
  env_fill app/.env APP_KEY "$(app_key)"
  key=$(docker compose run --rm --no-deps -T --entrypoint cat vitral-key /run/vitral-secrets/vitral_key 2> /dev/null || true)
  if [ -n "$key" ]; then
    env_fill app/.env VITRAL_KEY "$key"
  else
    say "no minted key yet: run 'docker compose up -d vitral-key', then this script again"
  fi
fi

say "done. Next: docker compose up --build (the first run pulls the Vitral engine image)"
