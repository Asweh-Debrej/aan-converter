# Testing guide

## Layers

| Layer              | Tool       | Location                                |
| ------------------ | ---------- | --------------------------------------- |
| Rust unit          | `cargo test` | `#[cfg(test)] mod tests` next to code |
| Rust integration   | `cargo test` | `src-tauri/tests/*.rs`                |
| Frontend unit      | Vitest     | `src/__tests__/*.test.ts(x)`            |
| Frontend component | Vitest + RTL | `src/__tests__/*.test.tsx`            |
| Lint               | ESLint, clippy | `pnpm lint`, `cargo clippy`         |
| Type               | tsc        | `pnpm typecheck`                        |

## Running everything

```powershell
pnpm typecheck
pnpm lint
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

## Frontend conventions

- Mock the Tauri IPC surface with `@tauri-apps/api/mocks` (`mockIPC`, `mockWindows`). The default setup in `vitest.setup.ts` clears mocks before each file.
- Test stores by acting on them directly (no need to mount components).
- For component tests, prefer `@testing-library/react` queries by role; avoid `getByTestId` unless there's no semantic option.

## Rust conventions

- Pure-Rust converters (`image_native`) get end-to-end tests because they don't need any external binary.
- FFmpeg-backed converter tests live under `#[ignore]` or are gated by detecting the sidecar; CI without sidecars must still pass `cargo test`.
- Use `tempfile::TempDir` for fixture I/O; never write into the repo.

## Coverage targets

We don't track coverage strictly during alpha. Aim to:

- Cover every code path in `security/paths.rs` (high-risk).
- Cover converter happy paths and one error per error variant.
- Cover store reducers and any non-trivial UI logic (drop zone state machine, etc.).

## Continuous integration

A future CI pipeline should run, in order:

1. `pnpm install --frozen-lockfile`
2. `pnpm fetch-binaries` (or restore from cache)
3. `pnpm typecheck && pnpm lint && pnpm test`
4. `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
5. `pnpm docs:link-check`
