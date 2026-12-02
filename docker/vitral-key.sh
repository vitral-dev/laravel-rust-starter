#!/bin/sh
# Runs in the engine image (service `vitral-key` in docker-compose.yml), after the engine is healthy.
# Keeps a working server key in /run/vitral-secrets/vitral_key, or mints one with `vitral keys create`.
# The key is never printed.
set -eu

key_file=/run/vitral-secrets/vitral_key
probe='{"path":"listMessages","args":{},"format":"json"}'

if [ -s "$key_file" ]; then
  code=$(curl -s -o /dev/null -w '%{http_code}' -X POST \
    -H "Authorization: Bearer $(cat "$key_file")" -H 'Content-Type: application/json' \
    -d "$probe" "$VITRAL_URL/api/query" || true)
  if [ "$code" = "200" ]; then
    echo "vitral-key: kept the existing server key"
    exit 0
  fi
  # 401: the stored value is not a working key (or was a prefix). Anything else
  # (engine 5xx, a brief blip) must not mint a second live key.
  if [ "$code" != "401" ]; then
    echo "vitral-key: probe returned HTTP $code; leaving the stored key" >&2
    exit 1
  fi
  echo "vitral-key: the stored key was rejected (HTTP 401); minting a new one"
fi

# `vitral keys create` prints the 12-character prefix (`vtk_` + 8 hex) on stderr,
# then the full key (`vtk_` + 64 hex) on stdout. Capture stdout only.
out=$(vitral keys create "laravel-demo-$(date +%s)") || {
  echo "vitral-key: 'vitral keys create' failed" >&2
  exit 1
}
key=$(printf '%s\n' "$out" | grep -oE 'vtk_[0-9a-f]{64}' | head -n 1 || true)
if [ -z "$key" ]; then
  echo "vitral-key: no vtk_ key in the output of 'vitral keys create'" >&2
  exit 1
fi

umask 077
printf '%s' "$key" > "$key_file.tmp"
chown "$KEY_OWNER" "$key_file.tmp"
mv "$key_file.tmp" "$key_file"
echo "vitral-key: minted a new server key (not printed)"
