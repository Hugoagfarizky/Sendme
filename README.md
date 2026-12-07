<div align="center">
  <img src="logos/export/sendme-logo.svg" alt="Sendme logo" width="88" height="88" />
  <h1>Sendme</h1>
  <p><strong>Send photos, videos and whole albums from your phone to your Windows laptop over local WiFi. No app on the phone.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Rust-Core-1D4ED8?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Tauri-v2-1E40AF?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/React-19%20%2B%20TypeScript-0F2A6B?style=flat-square&logo=react&logoColor=white" alt="React + TypeScript" />
    <img src="https://img.shields.io/badge/Status-v0.1%20(M4)-93C5FD?style=flat-square" alt="Status: v0.1, M4 done" />
  </p>
</div>

---

## How it works

1. Open **Sendme** on your laptop. It shows a QR code.
2. Scan it with your phone (Android or iPhone), or type the address shown and enter the 6-digit code. The Sendme page opens in the phone's browser. Add it to your home screen to skip this next time.
3. Pick photos and videos, or select all of an album and give it a name. Files arrive in `Pictures\Sendme\<Album>` in full quality, with their original dates.

Phone and laptop must be on the same WiFi (or the laptop on the phone's hotspot). Nothing goes through the internet.

## Features

- **No phone app.** Works in Android Chrome and iPhone Safari.
- **Whole albums.** Open the album's folder, select all, and name it. It becomes one folder on the laptop.
- **Original files.** Full quality, original names and dates. Large videos stream straight to disk.
- **Private on shared WiFi.** Only phones that scanned your QR code can send.
- **No duplicates.** Re-sending an album skips files that are already on the laptop.
- **Two phones at once**, with live progress on both the phone and the laptop.
- **History and notifications.** The last 50 albums stay listed after a restart, and Windows tells you when an album lands while Sendme is in the background.
- **Help when the phone can't connect.** Sendme checks the usual causes with you and can add its own Windows Firewall rule.

## Status

**v0.1 (M4 done):** the phone page, the laptop window with live transfers, saved history, notifications, firewall help, and a Windows installer. Tested end to end on Android; the iPhone check is still to run. See:

| Document | What's in it |
|---|---|
| [PRD.md](PRD.md) | Requirements, API, milestones and acceptance tests (Indonesian) |
| [PRODUCT.md](PRODUCT.md) | Users, purpose, principles and constraints |
| [DESIGN.md](DESIGN.md) | Visual system: the blue member of the Kairo · Vaulty · Nexo family |
| [AGENTS.md](AGENTS.md) | Guide for AI coding agents working on this repo |

## Development

```powershell
npm install
npm run tauri dev              # run the app
cargo test -p sendme-core      # core tests
npm run tauri build            # Windows installer (target/release/bundle/nsis)
```

Needs Rust (stable) and Node.js 20+.

## Stack

Rust · Tauri v2 · axum + tokio (LAN server) · React 19 + TypeScript + Tailwind CSS 4 · a framework-free phone page embedded in the binary.

## Family

Sendme shares its stack and brand grammar with [Kairo](https://github.com/Hugoagfarizky/Kairo) (amber) and [Vaulty](https://github.com/Hugoagfarizky/Vaulty) (violet).
