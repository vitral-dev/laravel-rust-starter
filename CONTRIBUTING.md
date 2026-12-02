# Contributing

Thanks for helping. Keep changes small and in the spirit of the starter: one readable demo.

## Developer Certificate of Origin (DCO)

Every commit must be signed off. The sign-off certifies that you wrote the change, or otherwise
have the right to submit it under this project's MIT license, as described in the
[Developer Certificate of Origin 1.1](https://developercertificate.org/).

Add the trailer with `git commit -s`:

```
Signed-off-by: Your Name <you@example.com>
```

The name and email must match the commit author. A pull request with unsigned commits cannot be
merged. To sign off the commits already on your branch, run `git rebase --signoff main` and
force-push.

## Before you open a pull request

- `cd app && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test` (with a Postgres
  reachable at `DATABASE_URL`)
- `cd app && npm run types:check && npm run check && npm run build`
- If you changed the scenes, compose, or scripts: `scripts/bootstrap.sh`,
  `docker compose up --build -d`, then `scripts/smoke.sh`

Never commit `.env`, `.vitral-dev/`, `scenes/auth.config.json`, or any key.
