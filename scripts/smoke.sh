#!/usr/bin/env bash
# End-to-end check of a running stack (`docker compose up`). Exits non-zero on the first failure.
#
#   1. waits for Vitral /health and Laravel /up
#   2. GET / (the board page) is 200
#   3. POST /messages through Laravel (with the CSRF cookie, like the browser)
#   4. POST /api/query listMessages with the vtk_ key: the text is there
#   5. GET /vitral/token: a guest JWT that the engine accepts for the same query
#
# The server key comes from $VITRAL_KEY, then .env, then the compose `vitral-secrets` volume.
# Secrets are never printed.
set -euo pipefail

cd "$(dirname "$0")/.."

APP=${SMOKE_APP_URL:-http://127.0.0.1:8000}
VITRAL=${SMOKE_VITRAL_URL:-http://127.0.0.1:8787}
WAIT_SECS=${SMOKE_WAIT_SECS:-600}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
jar="$work/cookies"

pass() { printf 'smoke: ok   %s\n' "$*"; }
fail() {
  printf 'smoke: FAIL %s\n' "$*" >&2
  exit 1
}

wait_for() {
  local url=$1 deadline=$((SECONDS + WAIT_SECS))
  until curl -fsS -o /dev/null --max-time 5 "$url"; do
    [ "$SECONDS" -lt "$deadline" ] || fail "$url did not answer within ${WAIT_SECS}s"
    sleep 2
  done
  pass "$url is up"
}

# POST /api/query listMessages with a Bearer credential; prints the JSON body.
list_messages() {
  curl -sS --max-time 10 -X POST "$VITRAL/api/query" \
    -H "Authorization: Bearer $1" -H 'Content-Type: application/json' \
    -d '{"path":"listMessages","args":{},"format":"json"}'
}

server_key() {
  if [ -n "${VITRAL_KEY:-}" ]; then
    printf '%s' "$VITRAL_KEY"
  elif [ -f .env ] && grep -q '^VITRAL_KEY=vtk_' .env; then
    grep '^VITRAL_KEY=' .env | head -n 1 | cut -d= -f2-
  else
    docker compose exec -T app cat /run/vitral-secrets/vitral_key 2> /dev/null || true
  fi
}

wait_for "$VITRAL/health"
wait_for "$APP/up"

code=$(curl -sS -o "$work/page.html" -w '%{http_code}' -c "$jar" "$APP/")
[ "$code" = 200 ] || fail "GET / answered $code"
grep -q 'Board' "$work/page.html" || fail "GET / did not render the Board page"
pass "GET / renders the board (200)"

# The XSRF-TOKEN cookie (URL-encoded in the jar) goes back as X-XSRF-TOKEN, as Inertia does.
xsrf=$(awk '$6 == "XSRF-TOKEN" { print $7 }' "$jar" | tail -n 1)
[ -n "$xsrf" ] || fail "GET / set no XSRF-TOKEN cookie"
xsrf=$(printf '%b' "${xsrf//%/\\x}")

text="smoke $(date +%s)-$RANDOM"
code=$(curl -sS -o /dev/null -w '%{http_code}' -b "$jar" -c "$jar" -X POST "$APP/messages" \
  -H "X-XSRF-TOKEN: $xsrf" -H "Referer: $APP/" --data-urlencode "text=$text")
case "$code" in
  302 | 303) pass "POST /messages redirected back ($code); listMessages must contain the text next" ;;
  *) fail "POST /messages answered $code (419 is CSRF; 422 is validation)" ;;
esac

key=$(server_key)
[ -n "$key" ] || fail "no vtk_ key: set VITRAL_KEY or start the stack with docker compose"

found=false
for _ in 1 2 3 4 5; do
  body=$(list_messages "$key" || true)
  if printf '%s' "$body" | grep -q '"status":"success"' && printf '%s' "$body" | grep -qF "\"$text\""; then
    found=true
    break
  fi
  sleep 1
done
[ "$found" = true ] || fail "listMessages (vtk_ key) does not contain the posted text; the POST may have been rejected (see 'docker compose logs app')"
pass "listMessages with the server key contains the new message"

code=$(curl -sS -o "$work/token.json" -w '%{http_code}' -b "$jar" -H 'Accept: application/json' "$APP/vitral/token")
[ "$code" = 200 ] || fail "GET /vitral/token answered $code"
guest=$(grep -o '"token":"[^"]*"' "$work/token.json" | cut -d'"' -f4)
[ -n "$guest" ] || fail "GET /vitral/token returned no token"
body=$(list_messages "$guest" || true)
printf '%s' "$body" | grep -qF "\"$text\"" \
  || fail "the engine did not accept the guest JWT (check scenes/auth.config.json and restart vitral)"
pass "a guest JWT from /vitral/token can read listMessages"

printf 'smoke: all checks passed\n'
