# AGENTS.md — Sendme

Guidance for AI coding agents (Claude Code, Codex, Cursor, …) working in this repository.

## What this is

Sendme is a Windows desktop app that receives photos and videos from phones over the local network. The laptop runs a small HTTP server inside a Tauri v2 app and shows a QR code. A phone scans it and sends files from its browser, with no app install. A whole gallery album can be sent at once and becomes one folder on the laptop.

Read these before making changes:
- [PRODUCT.md](PRODUCT.md): who it is for, principles, constraints (source of truth for product decisions).
- [PRD.md](PRD.md): requirements (`F-xx` IDs), API, milestones, acceptance tests. Written in Indonesian.
- [DESIGN.md](DESIGN.md): visual system (tokens, layout, rules). Currently a seed written before code.

Sibling apps by the same owner share stack and brand grammar: `D:\Github\Kairo` (amber) and `D:\Github\Vaulty` (violet). When unsure how something is done here, check how Vaulty does it (Cargo workspace layout, Tauri config) or Kairo (theme tokens, bento components).

## Status

M0 to M4 done: the receiver (axum server, key + 6-digit pairing code, batches, streaming uploads, sanitising, duplicates, dates, LAN address, QR) runs inside the Tauri app, the window shows the QR code, address and code, and the phone page (`phone/`, built into `phone/dist` and embedded by `sendme-core`) pairs, picks photos and videos through one From Files picker (a whole album is its folder, "select all", plus an album name) and sends them. M2 passed on a real Android phone (6 albums, 259 photos and videos, original dates kept); the iPhone check (50 photos) is still for the owner to run. M3 added the live Transfers list (built in `src/lib/transfers.ts` from receiver events; per album: progress, failed files with reasons, "Show files", Open folder, Clear finished), a save-folder chip in the top bar, and a Settings panel (save folder via the native folder picker, theme System/Light/Dark, stored in settings.json and applied to the title bar). M4 added saved history (`src-tauri/src/history.rs`: the last 50 albums in `history.json` next to settings.json, recorded when a batch finishes or is cancelled, merged into the Transfers list at start; Clear finished empties it), a Windows notification when an album ends while the window is not focused (`tauri-plugin-notification`), the "Phone can't connect?" panel (`src/components/HelpPanel.tsx`, shown after 60 s with no phone or from the links in the QR card and Settings; its firewall button runs `src-tauri/src/firewall.rs`, which adds an inbound rule for the running exe on Private/Domain networks through a UAC prompt), and the NSIS installer (`npm run tauri build` → `target/release/bundle/nsis`). Still open: the iPhone check, and the P1/P2 items listed in PRD §5 (port and adapter settings, start with Windows, tray, MCP).

Toolchain note: Rust is `stable-x86_64-pc-windows-gnu`. `src-tauri/build.rs` carries Vaulty's MinGW manifest fix. Tauri crates are pinned to Vaulty's working set, and Cargo.lock pins `tauri-codegen` at 2.6.3. Don't run a bare `cargo update`.

## Stack

- **Rust** (edition 2021), Cargo workspace.
- **Tauri v2** desktop shell (WebView2 on Windows).
- **axum + tokio** for the LAN server, running inside the Tauri process.
- **React 19 + TypeScript + Tailwind CSS 4 + Vite**, with `lucide-react` icons and `zustand` state (same as Vaulty) for the desktop UI.
- **Phone page:** framework-free TypeScript + CSS built by Vite, embedded into the binary with `rust-embed`, served at `/`.

## Layout (planned)

```
Cargo.toml            workspace
crates/sendme-core/   server, storage, dedupe, sanitising, IP discovery, QR (no Tauri dependency)
src-tauri/            Tauri app: commands, events, settings, tray, icons
src/                  desktop UI (React)
phone/                phone page (TS + CSS)
logos/                logo concepts; logos/export/sendme-logo.svg is the final mark
```

Keep `sendme-core` free of Tauri so it can be unit-tested and reused (for example by a future MCP binary, as in Vaulty).

## Commands (once scaffolded)

```powershell
npm install
npm run tauri dev                      # run the desktop app with hot reload
cargo test -p sendme-core              # core unit/integration tests
cargo clippy --workspace -- -D warnings   # needs `rustup component add clippy`
npm run typecheck
npm run tauri build                    # NSIS installer in target/release/bundle
npx tauri icon logos/export/sendme-logo.svg   # regenerate all app icons
```

Settings live in `%APPDATA%\com.sendme.app\settings.json` (`key`, `saveRoot`, `port`), read once at start. Gotcha: shell tools run by an agent inside the Claude desktop app are packaged (MSIX), so their writes to `%APPDATA%` land in `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\...`, and they read that copy back. The app started from the user's own terminal reads the real file. To change the real settings, run the edit in the user's terminal, then restart the app.

## Rules

### Ask first
- Before installing or adding dependencies (npm or cargo), and before large scaffolding steps. The owner wants to see the plan first.
- Before changing anything in `PRODUCT.md` or the brand mark.

### Security (non-negotiable)
- Every `/api/*` route checks the `X-Sendme-Key` header with a constant-time compare. The only route without it is `POST /api/pair`, which trades the one-time 6-digit code for the key and replaces the code after 5 wrong tries. There are no other unauthenticated routes except the phone page itself.
- Never build a filesystem path from client input without sanitising it. Strip `..`, separators, Windows-reserved characters and names, and trailing dots and spaces. Then verify the final path is inside the save root (canonicalise and check the prefix). Add a test for every new path input.
- Write uploads to `*.sendme-part` and rename only after the byte count matches `Content-Length`. Delete the part file on error or cancel.
- No telemetry and no outbound internet requests. The app talks only to the LAN.

### Performance
- Stream request bodies straight to disk (`tokio::fs::File` + body stream). Never buffer a whole file in memory, because videos can be several GB.
- Throttle progress events to the UI (at most about 10 per second per file).

### UI
- UI copy is **English**, in sentence case. Follow DESIGN.md tokens. Don't hard-code colours that have a token.
- Every screen needs light and dark themes and every state listed in DESIGN.md (waiting, connected, receiving, done, failed, no network, firewall help).
- The phone page must work in iPhone Safari and Android Chrome. It has one file picker, From Files, with no `accept` filter, so phones open their Files app. A gallery picker (`accept="image/*,video/*"`) was tried and removed: Chrome did not open the owner's Gallery app. There is no folder picker (`webkitdirectory`), because the owner wants album picking through Files, and Android's folder picker does not show gallery albums. Feature-detect, don't sniff; the user agent is only used for iPhone-specific help text and the default device name.

### Code style
- Rust: `rustfmt` defaults, `thiserror` for library errors, `anyhow` only at the app edge. No `unwrap()` on anything that comes from the network or the disk.
- TypeScript: `strict` on, no `any`. Keep components small, as in Kairo's `src/components`.
- Keep comments for the *why*. Don't narrate the code.

## Testing

- `sendme-core`: unit tests for sanitising, duplicate resolution (`name (1).ext`), folder naming and the auth check. Integration tests that start the axum router and upload through it (including a cancelled upload and a large streamed body).
- Before calling a milestone done, run the matching acceptance checks in PRD §11. Tests that need a real phone (album from Android, 50 photos from iPhone) are done by the owner: say which ones still need doing.

## Brand

- The mark is the blue **Ribbon S** in `logos/export/sendme-logo.svg`: a `#1D4ED8 → #0F2A6B` tile with `#BFDBFE` / `#93C5FD` blades, built like the Kairo, Vaulty and Nexo marks. Don't redraw it. Regenerate icons from the SVG.
- In React, render it through a `BrandLogo` component with the same markup as the SVG, as Kairo and Vaulty do.
