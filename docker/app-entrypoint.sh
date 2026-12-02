#!/bin/sh
# Reads the server key minted by the `vitral-key` service (unless VITRAL_KEY is set), runs the
# migrations, then serves. With arguments, runs that command instead (e.g. `route:list`).
set -eu

if [ -z "${VITRAL_KEY:-}" ] && [ -r /run/vitral-secrets/vitral_key ]; then
  VITRAL_KEY=$(cat /run/vitral-secrets/vitral_key)
  export VITRAL_KEY
fi

if [ "$#" -gt 0 ]; then
  exec /app/laravel-vitral-starter "$@"
fi

/app/laravel-vitral-starter migrate --force
exec /app/laravel-vitral-starter
