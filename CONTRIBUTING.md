# Contributing

Thanks for your interest. Please open an issue describing the proposed change before submitting a large PR.

## Workflow

1. Fork and create a topic branch from `main`.
2. `pnpm install`
3. `pnpm fetch-binaries` to grab the FFmpeg sidecar locally.
4. Make your change with tests.
5. Run the full local gate:
   ```powershell
   pnpm typecheck
   pnpm lint
   pnpm test
   cargo test --manifest-path src-tauri/Cargo.toml
   cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
   ```
6. Open a PR using the template in `.github/PULL_REQUEST_TEMPLATE.md`.

## Style

- Rust: rustfmt + clippy. Prefer explicit error types; avoid `unwrap()` in non-test code.
- TypeScript: ESLint + tsc strict. No `any`, no `// @ts-ignore` without a brief justification comment.
- UI strings: avoid em dashes and emojis (the project ships in many locales).
- Comments: explain *why*, not what. Don't add comments to code you didn't touch.

## Commit messages

Follow [Conventional Commits](https://www.conventionalcommits.org/), e.g. `feat(queue): persist progress at 5% intervals`.

## Tests

- Add unit tests next to the code (Rust: `#[cfg(test)] mod tests`; TS: under `src/__tests__/`).
- Add integration tests for new converters under `src-tauri/tests/`.
- UI changes should be reflected in `docs/user/` if user-visible.
