# Vendored: `@vitral-dev/client`

The TypeScript client of the Vitral engine, copied from the `client/` folder of
<https://github.com/vitral-dev/vitral> (MIT, see `LICENSE` and `auth/LICENSE`). It is not
published to npm, so this starter keeps a copy.

- The client API is unchanged. Only the test files (`*.test.ts`, `auth/test/`) were removed.
- `README.md` links to paths in the engine repository, not in this starter.
- The board page imports `vitral.ts` as `@vitral-dev/client`. Vite and TypeScript alias that name to
  this folder (`app/vite.config.ts`, `app/tsconfig.json`) and compile it from source, so `dist/` and
  a build step are not needed.

To update it, copy `client/` from the engine repository again and drop the tests.
