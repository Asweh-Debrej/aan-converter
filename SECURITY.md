# Security policy

Aan Converter is a fully-offline desktop application. It never opens an outbound network connection at runtime. All processing happens on the user's machine.

## Reporting a vulnerability

Please email security@aan.invalid with a description of the issue, reproduction steps, and (if possible) a proposed mitigation. We respond within five business days. Do not file public issues for security problems.

## Threat model

| Asset                            | Threat                              | Mitigation                                                                                       |
| -------------------------------- | ----------------------------------- | ------------------------------------------------------------------------------------------------ |
| User files (read & written)      | Path traversal via crafted filename | Filenames are sanitised; output paths are resolved + canonicalised; renaming is atomic.          |
| Bundled FFmpeg sidecar            | Argument injection                  | Args are passed as an `Vec<String>` to `Command::args`; no shell interpolation.                  |
| WebView                          | Remote content / phishing            | CSP allows only self, asset, and IPC origins. No remote scripts or images.                       |
| Plugin capabilities (fs, dialog) | Over-scoped permissions             | Permissions enumerated explicitly in `src-tauri/capabilities/default.json`; nothing wildcarded.  |
| Database (sqlite)                | Concurrent corruption               | WAL mode, busy_timeout 5s, all writes through `sqlx::query!` parameterised statements.           |
| Cancellation / leakage           | Partial writes after cancel         | `<stem>.partial.<ext>` staging files; cleaned up on cancel/error.                                |

## Supply chain

- We pin exact versions in `package.json` and `Cargo.toml`.
- Tauri plugin permissions are reviewed at every dependency bump.
- FFmpeg builds are downloaded from a small allowlist of upstream mirrors (`scripts/fetch-binaries.mjs`). Verify checksums before promoting a new build into a release.
- `pnpm audit` and `cargo audit` should be run before tagging a release.
