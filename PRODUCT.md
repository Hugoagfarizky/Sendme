# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

Two surfaces, both rendered as web UI:
- **Desktop app**: Tauri v2 window on Windows (WebView2).
- **Phone page**: a mobile web page the desktop app serves over the local network, opened in Chrome (Android) or Safari (iPhone).

## Stack

Rust + Tauri v2 for the desktop app, with React + TypeScript + Tailwind CSS in the window, the same as the sibling apps Kairo and Vaulty. The phone page is plain HTML/CSS/TypeScript bundled by Vite and served by the Rust app. Chosen by the user ("pakai rust, seperti kairo, vaulty dan nexo").

## Users

The owner, on a home or office WiFi, with one Android phone and one iPhone. They want photos and videos from either phone on their Windows laptop without cables, cloud uploads or installing an app on the phone. Built for personal use first, but kept clean enough to release later on GitHub with a Windows installer, like Kairo and Vaulty.

## Product Purpose

Move photos and videos from a phone to the laptop over the local network, quickly and in full quality, including a whole gallery album in one go. Success means: scan a QR code, choose files or an album, and they land in a predictable folder on the laptop with their original dates kept.

## Positioning

Nothing to install on the phone, and no account, cloud or internet needed. The laptop app is the server and the phone uses only its browser. Album sends keep the album's name as a folder on the laptop.

## Operating Context

- Phone and laptop are on the same WiFi, or the laptop is on the phone's hotspot.
- The laptop app runs while sending. Windows Firewall asks once to allow it on Private networks.
- Android Chrome can pick a whole folder (for example `DCIM/Camera`). iPhone Safari cannot pick folders, so on iPhone the user selects every photo of an album in the system photo picker and types an album name.
- Videos can be several GB, so transfers must stream to disk.

## Capabilities and Constraints

- Version 1 sends in one direction only: phone to laptop. Laptop to phone is a later feature.
- UI language: English.
- Windows first. macOS and Linux are not targeted yet.
- iPhone may convert HEIC photos to JPEG when they are picked in the browser. This is iOS behavior, not something Sendme controls.
- Undecided: the installer format (NSIS like Kairo, or NSIS + MSI like Vaulty) and whether to add an MCP server like the sibling apps.

## Brand Commitments

- Sendme belongs to the same family as Kairo (amber), Vaulty (violet) and Nexo (teal). Its mark uses the shared construction: a 120×120 tile with rx 28 and a diagonal gradient, and a letter built from a white stem and two tinted blades.
- Sendme's mark is the blue **Ribbon S**: tile gradient `#1D4ED8` → `#0F2A6B`, blades `#BFDBFE` and `#93C5FD`. Source: `logos/export/sendme-logo.svg`.

## Evidence on Hand

- Logo: `logos/export/sendme-logo.svg`. Concepts and the sibling marks for comparison: `logos/preview.html`.
- No users, testimonials or benchmarks exist yet. Do not invent any.

## Product Principles

1. The phone needs nothing but a browser. Never require an app install or an account.
2. Files arrive untouched: original quality, original names, original dates.
3. Albums stay albums: an album sent from the phone becomes one folder on the laptop.
4. Safe on a shared network: only a phone that scanned this session's QR code can send.
5. Re-sending is harmless: files already on the laptop are skipped, not duplicated.

## Accessibility & Inclusion

The phone page is used one-handed on small screens, so it needs large touch targets and readable progress. No other product-specific requirement has been set.
