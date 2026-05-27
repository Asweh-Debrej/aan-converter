# ADR 002: Vite + TanStack Router (no Next.js)

- Status: Accepted
- Date: 2026-05-25

## Context

We need a SPA-style frontend that loads from `dist/index.html` inside the Tauri webview. No SSR, no server routes, no image optimisation pipeline.

## Decision

Use Vite 5 for the bundler and dev server, and TanStack Router 1 for routing.

## Rationale

- Vite gives us fast HMR and a tiny config surface; pairs cleanly with Tauri's `beforeDevCommand`.
- No need for a Node server, file-system routing, or RSC. Next.js would be all overhead.
- TanStack Router has first-class type safety and supports code-based route trees, which we prefer for explicitness over file-system magic.

## Trade-offs

- We lose `next/image`, `next/font`, route prefetching heuristics, etc. We don't need them: local assets only.
- Code-based routes mean we add new screens by editing `src/router/index.tsx` rather than dropping a file. Acceptable for a small app.

## Alternatives considered

- **Next.js (static export)**: Adds a second build step, framework constraints, and complicates Tauri integration. Rejected.
- **React Router**: Considered. TanStack chosen for better TypeScript ergonomics and built-in search-params handling.
