---
name: Sendme
description: Phone-to-laptop photo and video transfer over local WiFi. Blue member of the Kairo · Vaulty · Nexo family.
---

<!-- SEED: established with the user before implementation; re-run /impeccable document once there's code to capture the actual tokens and components. -->

# Design System: Sendme

## Overview

**Thesis: a calm receiving desk.** The laptop window is a desk where things arrive: one royal-to-navy card wearing the logo tile holds the QR code like a doorway, and everything else is a quieter tone of the same blue, so arriving files and their progress are the only motion on screen. The phone page is the same desk at hand scale: one decision per screen, one big action under the thumb.

**Family, not a new world.** Sendme is the blue member of the family. It inherits the grammar of Kairo's *Amber Bento*: a softly glowing canvas, rounded bento cards, one hero card painted in the brand tone, light and dark themes driven by `light-dark()`, Segoe UI Variable, and brand-tinted shadows. Only the hue changes: amber becomes the navy-blue of the Ribbon S tile. This was the user's call ("samakan" with Kairo, Vaulty and Nexo), so no separate visual-direction round was run.

**Physical scene.** One person at a desk at home or in an office, by day or evening, with a phone in one hand and the laptop in front of them. The theme follows the system setting (light by day, dark in the evening). Neither theme is the "real" one, and both must be finished.

**Mode.** Both surfaces are *Operate* screens: scanability, clear states and native expectations come before expression. The brand shows up in precise details: the navy hero, the Ribbon S, and the blade tints used in progress fills.

**Motion grammar.** Things arrive and settle. A new file row slides in 8 px and fades in over 160 ms. Progress fills move linearly. A finished batch gets one brief tint flash and then rests. No looping decoration. With `prefers-reduced-motion`, everything becomes instant except progress fills.

**Signature moment.** When a phone connects, the QR card's caption changes from "Scan with your phone" to the device name with a soft blade-blue pulse around the QR tile, so the person at the laptop knows it worked before the first file arrives.

## Colors

**Strategy: Committed, one hue.** Every surface is a tone of the Ribbon S blue, so the window reads as the logo's world rather than a grey app with a blue logo (the user's call: "satu vibes dengan logonya", "pakai warna biru tapi tonenya beda-beda"). Tones step by role: the canvas is the deepest (dark) or palest (light) blue, cards sit one step away from it, tiles one more, and the QR doorway wears the logo tile's own gradient. Blue means *Sendme / in progress*. Green means *saved*. Red means *failed*. Grey-blue (`--text-muted`) means *skipped / already on laptop*.

Contrast checked (WCAG AA): muted text ≥ 4.9:1 on cards and tiles in both themes, hero muted text 4.7:1 at the gradient's brightest corner.

### Primary (brand blue, from the Ribbon S)
| Token | Light | Dark | Role |
|---|---|---|---|
| Logo tile | `#1D4ED8` → `#0F2A6B` | same | The logo, and the hero card (`--surface-hero`) |
| `--brand-blade-1` / `--brand-blade-2` | `#BFDBFE` / `#93C5FD` | same | Logo blades, the hero's blade echo, selection |
| `--accent-solid` | `#1D4ED8` | `#60A5FA` | Primary buttons, active progress, links |
| `--accent-solid-hover` | `#1E40AF` | `#93C5FD` | Hover/pressed |
| `--accent-solid-text` | `#FFFFFF` | `#081638` | Text on accent |

### Hero (the QR doorway card)
| Token | Value (both themes) |
|---|---|
| `--surface-hero` | `linear-gradient(152deg, #1D4ED8 0%, #163A9E 48%, #0F2A6B 100%)` |
| `--surface-hero-elevated` | `rgba(255,255,255,.12)` |
| `--text-on-hero` / `--text-on-hero-muted` | `#F5F8FF` / `#C6D8FC` |
| `--qr-tile` | `#FFFFFF` (the QR stays dark-on-white in both themes so every phone camera reads it) |
| `--hero-warning-dot` / `--hero-saved-dot` / `--hero-failed-dot` | `#FBBF24` / `#34D399` / `#FCA5A5` |
| `--shadow-hero` | `0 18px 40px -18px rgba(29,78,216,.55)` light / `0 18px 44px -16px rgba(0,0,0,.7)` dark |

### Blue tones (surfaces and text)
| Token | Light | Dark |
|---|---|---|
| `--canvas-bg` | `#DCE7FB` | `#07112A` |
| `--canvas-glow-1` | `rgba(255,255,255,.9)` | `rgba(59,130,246,.13)` |
| `--canvas-glow-2` | `rgba(29,78,216,.16)` | `rgba(29,78,216,.2)` |
| `--surface-card` | `#F7FAFF` | `#0E1B3E` |
| `--surface-subtle` | `#EBF2FE` | `#13234D` |
| `--surface-tile` / `-hover` | `#DDE8FD` / `#CBDCFB` | `#1A2D5C` / `#22386F` |
| `--text-primary` | `#0B1B45` | `#EAF1FF` |
| `--text-secondary` | `#3A4F83` | `#AABFE9` |
| `--text-muted` | `#4D6194` | `#869DCC` |
| `--border-subtle` / `-strong` | `rgba(15,42,107,.09)` / `.2` | `rgba(147,197,253,.1)` / `.22` |

The phone page (`phone/src/style.css`) uses the same values under shorter names (`--canvas`, `--card`, `--tile`, `--hero`…), and its progress card wears the same gradient.

### Status
| Token | Light | Dark | Meaning |
|---|---|---|---|
| `--status-saved` | `#047857` | `#34D399` | File saved, batch complete |
| `--status-skipped` | `--text-muted` | `--text-muted` | Already on laptop (never alarming) |
| `--status-warning` | `#B45309` | `#FBBF24` | Firewall or network help, waiting |
| `--status-failed` | `#DC2626` | `#F87171` | Failed file or batch |

### Named Rules
- **One gradient field.** Only the QR/hero card (and the phone's progress card) wears the logo gradient. Other cards are flat blue tones. Two gradient cards make neither one the doorway.
- **Blue is the world, bright blue is motion.** Surfaces are quiet blue tones; the saturated accent appears only while something is moving or can be pressed. A finished row turns green or grey-blue.
- **The QR is always white.** It is never inverted for dark mode and never tinted.

## Typography

**Desktop:** `"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif` (the family face, shared with Kairo). **Phone:** `system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`, so it feels native in Safari and Chrome. **Numbers:** `font-variant-numeric: tabular-nums` everywhere a size, percent, speed or count updates live, so digits don't jitter.

### Hierarchy (starting scale)
| Role | Desktop | Phone | Weight |
|---|---|---|---|
| Display (hero headline, e.g. "Scan to send") | 28 px / 1.15 | 26 px / 1.2 | 650 |
| Title (card titles, batch/album name) | 17 px / 1.3 | 18 px / 1.3 | 600 |
| Body | 14 px / 1.5 | 16 px / 1.5 (16 px stops iOS from zooming into inputs) | 400 |
| Caption / meta (sizes, times, device) | 12 px / 1.4 | 13 px / 1.4 | 500 |
| Big number (progress %, file count) | 32 px / 1 | 40 px / 1 | 650, tabular |

### Named Rules
- **Sentence case** for every label and button ("Send an album", not "Send An Album").
- **No mono for decoration.** The address `192.168.1.7:47820` is the only monospaced text (`"Cascadia Code", Consolas, monospace`).

## Layout

**Desktop window:** default 1100 × 720, minimum 900 × 600. Top bar (logo, "Sendme", save-folder chip, settings). Below it, a two-column bento on the glowing canvas with 16 px gaps and 20 px outer padding:
- **Left column (fixed 340 px):** the navy QR hero card: QR (up to 236 px on a white tile), then a hairline and the no-scan path ("Or type this in your phone's browser", the address in mono, and the 6-digit code at 30 px tabular with a "Show a new code" icon button), with a status line at the bottom. Stat tiles (today's files, connected phones) come later, under the card.
- **Right column (fluid):** the transfers card, a scrollable list of batches grouped by album. Each batch has a header (album, device, count, size, Open folder) and file rows (thumbnail-free name, size, per-file bar).
- **Below 1000 px wide:** the stat tiles fold under the QR, but the two columns stay.

**Phone page:** single column, max width 480 px, 20 px side padding, `env(safe-area-inset-*)` respected. The primary action sits in a sticky bottom bar (56 px button) within thumb reach. One decision per screen: *Choose → Review → Sending → Done*.

**Rhythm:** a 4 px base. Card padding is 20 px. Space above a section heading is larger than below it (24 / 12).

## Elevation & Depth

Flat cards on a softly lit canvas, as in Kairo. Depth comes from brand-tinted shadows, not borders (the hero has its own blue-lit `--shadow-hero`, listed under Colors):
- `--shadow-card`: `0 10px 30px -16px rgba(15,42,107,.22)` light / `0 12px 32px -14px rgba(2,6,23,.7)` dark.
- `--shadow-float` (dialogs, popovers, hover on actionable cards): `0 16px 36px -18px rgba(15,42,107,.3)` light / `0 18px 40px -16px rgba(2,6,23,.8)` dark.

No glassmorphism and no glowing edges. The only gradient is the logo tile, worn by the hero card; buttons and other cards stay flat.

## Shapes

The corner language follows the logo tile, whose 28-unit radius on a 120-unit tile is about 23%:
- Hero card: 28 px. Bento cards: 24 px. Tiles, buttons and inputs: 16 px. QR white tile: 20 px. Chips and progress bars: fully round.
- The Ribbon S blades' slant is the only angular motif. It may appear once, as a cropped blade shape on the hero card's corner, and never as repeated decoration.

## Do's and Don'ts

### Do:
- Keep Sendme recognisably a sibling of Kairo and Vaulty: same canvas glow, card radii, type and shadow grammar, with blue in amber's place.
- Show state in words *and* colour ("Saved", "Already on laptop", "Failed – retry") so nothing relies on colour alone.
- Give every live number tabular figures and an `aria-live="polite"` region on the phone.
- Design both themes for every state: waiting, phone connected, receiving, done, failed, no network, firewall help.
- Use `lucide-react` icons at 18–20 px with 1.75 stroke, the same as the siblings.

### Don't:
- Don't put the logo gradient on more than the one hero card, and never on buttons.
- Don't invert or tint the QR code.
- Don't use spinners for transfers. Show real bytes and percent.
- Don't show thumbnails of every file in v1. Names, sizes and counts are enough, and decoding thousands of images in WebView costs memory.
- Don't add confetti, sounds or celebratory animation on completion. One calm tint flash is the whole celebration.
