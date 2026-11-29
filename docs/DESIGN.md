# Exo Cinema Design System

Exo Cinema shares Exo Launcher's **True `#000000` AMOLED Obsidian Void** aesthetic, **Adaptive Liquid Glass** architecture, critically-damped motion language, bounded no-scroll dialog discipline, and custom AMOLED hairline scrollbar. Every visual asset (fonts, icons, shaders) stays strictly local in accordance with [`PRIVACY.md`](../PRIVACY.md).

## Source of Truth

| Area | Files |
| --- | --- |
| Palette, Adaptive Glass & Scrollbar | `src/ExoCinema/wwwroot/glass.css`, `src/ExoCinema/wwwroot/boot.js` |
| Library, Settings, Dialogs & Motion | `src/ExoCinema/wwwroot/app.css`, `src/ExoCinema/wwwroot/app.js`, `src/ExoCinema/wwwroot/index.html` |
| Player Overlay & GPU Video Glass | `src/ExoCinema/wwwroot/player.css`, `src/ExoCinema/wwwroot/player.js`, `src/ExoCinema/Shaders/exo-glass.glsl` |
| Boot Splash & Profile Room | `src/ExoCinema/wwwroot/boot.css`, `src/ExoCinema/wwwroot/profile.css`, `src/ExoCinema/wwwroot/profile-cinema.css` |
| Local Icons & Interactions | `src/ExoCinema/wwwroot/icons.js`, `src/ExoCinema/wwwroot/window.js` |
| Setup Window | `setup/page/index.html`, `setup/page/setup.css`, `setup/page/setup.js` |
| Automated Parity Checks | `tests/amoled-adaptive-glass.test.mjs`, `tests/look-and-banner.test.mjs`, `tests/player-idle.test.mjs` |

---

## 1. True `#000000` AMOLED "Exo Obsidian Void" Palette

Every resting page, panel, card, tile, control, modal, and setup surface is true `#000000` OLED-off black. There are zero resting gray slabs (`#121212`, `#1e1e1e`, `#272727`). Depth and structure come exclusively from a monotonic 1px architectural hairline border ladder, while fills appear only on active interaction (hover, press, selection).

### Surface & Ink Tokens (`wwwroot/glass.css`)

| Role | Token | Value | Contrast vs `#000000` |
| --- | --- | --- | --- |
| Void canvas & all resting surfaces | `--color-bg`, `--exo-solid-fill`, `--exo-solid-panel`, `--exo-tile` | `#000000` | — |
| Primary ink (halation-free) | `--color-fg`, `--exo-panel-ink` | `#F2F3F5` | 18.8:1 (AAA) |
| Secondary ink | `--color-secondary`, `--exo-glass-secondary` | `#D0D2D9` | 13.7:1 (AAA) |
| Muted ink | `--color-muted` | `#B0B3BC` | 9.9:1 (AAA) |
| Faint ink | `--color-faint` | `#858892` | 5.9:1 (AA+) |
| Ink on primary fill | `--color-primary-fg` | `#000000` | 18.8:1 (AAA) |

### Semantic Accents

| Semantic Role | Token | Value | Fill / Border Tint |
| --- | --- | --- | --- |
| Primary accent (Glacial Cobalt) | `--color-accent` | `#60BAFF` | `rgb(96 186 255 / 0.14)` / `0.34` |
| Accent hover | `--color-accent-hover` | `#82CAFF` | — |
| Positive / active switch (Jade) | `--color-good` | `#3AD992` | `rgb(58 217 146 / 0.14)` / `0.34` |
| Destructive / error (Coral) | `--color-bad` | `#FF7575` | `rgb(255 117 117 / 0.14)` / `0.36` |
| Warning (Amber) | `--color-warn` | `#FBC24E` | `rgb(251 194 78 / 0.14)` / `0.34` |

### Architectural Hairline Border Ladder & Interactive States

Borders use `--exo-hair` (computed to one physical device pixel in `app.js › setHair`):

| Elevation | Token | Value | Usage |
| --- | --- | --- | --- |
| Inner float divider | `--exo-float-line` | `rgb(255 255 255 / 0.06)` | Subtle internal dividers |
| Standard divider | `--exo-hairline` | `rgb(255 255 255 / 0.08)` | Row separators, sidebar divider |
| Panel / card rim | `--exo-card-border` | `rgb(255 255 255 / 0.12)` | Banners, placeholders, cards, rows |
| Control rim | `--exo-control-border` | `rgb(255 255 255 / 0.15)` | Resting buttons, fields, pills |
| Floating modal / hover rim | `--exo-border-elevated` | `rgb(255 255 255 / 0.20)` | Settings sheet, dialogs, hovered controls |
| Pressed / strong rim | `--exo-border-strong` | `rgb(255 255 255 / 0.24)` | Active press borders |

Interactive-only states (never resting surfaces):
- Hover fill: `--hover-fill: rgb(255 255 255 / 0.065)`
- Pressed fill: `--exo-pressed: rgb(255 255 255 / 0.105)`
- Selected row fill: `--exo-selected: rgb(255 255 255 / 0.12)`
- Track fill: `--exo-track: rgb(255 255 255 / 0.15)`
- Primary button hover / press: `#DCDDE2` / `#C6C8CE`

---

## 2. Adaptive Liquid Glass Rules

Liquid Glass is reserved exclusively for chrome physically floating over live artwork or video. Over pure `#000000` black chrome, blur automatically shuts off to zero GPU passes.

### Rules & Guarantees

1. **Auto-shutoff over `#000000` black:**
   - Default `.exo-glass` and `.exo-glass.is-panel` render with `backdrop-filter: none`, `background-color: #000000`, and a crisp 1px architectural rim (`0.15` for controls, `0.20` for panels/sheets).
   - `app.js › updateAdaptiveGlass()` measures visible media artwork rectangles (`.hero-art`, `.art img`, `.exo-profile-backdrop-layer.is-on`, `.exo-profile-banner`) against floating chrome (`.bar .exo-glass`, `#palette .palette-panel`, `#sources`, `.notices .notice`) via `glassBackdropForRect(rect, mediaRects)` and sets `data-glass-backdrop="media"` only on overlap; otherwise `data-glass-backdrop="black"`.
   - When modal scrims (`Settings`, `Onboarding`, `What's New`, `Account Offer`, `Update Offer`) are active, floating dialogs remain solid `#000000` with a 1px elevated border (`0.20`).
2. **Dark crystal glass over artwork & video:**
   - Over hero/poster artwork (`.is-over-art`, `.is-over-media`, `[data-glass-backdrop="media"]`), controls activate `backdrop-filter: blur(10px) saturate(1.52) brightness(0.68)` over `rgb(0 0 0 / 0.46)`, and menus/panels activate `blur(18px–20px) saturate(1.45–1.48) brightness(0.62–0.64)` over `rgb(0 0 0 / 0.54–0.56)`.
   - Over live video playback (`#stage`), mpv renders GPU blur natively inside `Shaders/exo-glass.glsl` (sigma `9.5` / saturation `1.52` / brightness `0.40` for controls; sigma `18.0` / saturation `1.45` / brightness `0.54` + CSS `rgb(0 0 0 / 0.44)` for panels).
   - **GLSL over-black bypass:** `player.js › glassShapes()` emits `exoN = 0` (skipping both `//!WHEN exoN 0 >` shader passes) whenever idle, solid mode, or before live video frames render (`!hasActiveVideo()`). During active playback, `exoIsBlackSpan()` in `exo-glass.glsl` probes the horizontal/vertical blur span and short-circuits pure `#000000` letterbox bars or fade-to-black frames directly to `vec4(0.0, 0.0, 0.0, 1.0)`.
3. **Zero fake drop shadows & zero cursor-shine:**
   - All outer blur drop shadows (`--glassy-shadow-raised`, soft elevation halos, switch thumb drop shadows, boot splash glow blobs) are eliminated.
   - All cursor-following hover spotlights and press radial light gradients (`--glass-x`, `--glass-y`, `.exo-glass::after`) are eliminated.
4. **Solid, high-contrast & accessibility overrides:**
   - `:root[data-material="solid"]`, `@media (prefers-contrast: more)`, and `@media (forced-colors: active)` force `backdrop-filter: none` everywhere.

---

## 3. Motion & Animations

Motion runs on compositor-friendly properties (`transform`, `translate`, `scale`, `opacity`), uses critically-damped springs with zero overshoot, and stays fluid at 120–240 Hz.

| Token | Value | Role |
| --- | --- | --- |
| `--ease-spring` | Critically-damped `linear(...)` curve | Sheets, popovers, switches, card lift, progress, onboarding steps |
| `--ease-snappy` | `cubic-bezier(0.2, 0.9, 0.25, 1)` | Hover/focus fills, border transitions |
| `--ease-out` | `cubic-bezier(0.22, 1, 0.36, 1)` | Opacity fades, scrims, player chrome hide/show |
| `--dur-press` | `75ms` | Press scale (`0.97`) |
| `--dur-quick` | `100ms` | Hover/color state changes |
| `--dur-base` | `135ms` | Opacity fades, scrims |
| `--dur-snappy` | `145ms` | Scrub bar expand & thumb scale |
| `--dur-popover` | `150ms` | Menus, Ctrl+K palette |
| `--dur-move` | `170ms` | Sheets, switches, card lift, notices |
| `--dur-smooth` | `195ms` | Settling transitions |
| `--dur-flight` | `230ms` | Player HUD fade/slide, boot settle |
| `--dur-arrive` | `250ms` | Arrival transitions |

**Reduced Motion & Background Pause:**
- Both `:root[data-exo-motion="reduce"]` (synced Exo preference) and `@media (prefers-reduced-motion: reduce)` disable travel, scale, spring, and looping animations.
- `html[data-exo-inactive="true"]` pauses all looping animations (`spinner`, search spinner, busy progress bars, skeleton shimmer, profile ring) when the window is unfocused or hidden.

---

## 4. Bounded Dialogs & Custom AMOLED Scrollbar

### No Unnecessary Scrolling on Bounded Views

- **Settings (`1200×820` max):** Compact `50px` rows, `24px` section headers, and `16px` section gaps allow every Settings tab (`Account`, `Playback`, `Jellyfin`, `Storage`, `About`) to fit cleanly at `1280×800`, `1440×900`, and `1920×1080` without vertical scrolling at rest. Scrolling activates automatically only when an inline form or sessions list expands beyond viewport height, and `.settings-scroll.is-scrollable` applies a bottom edge fade only when actually overflowing.
- **Sign-in Room, Onboarding, Account Offer, Update Offer, Setup (`460×520`):** Sized to fit without unnecessary vertical scrolling on standard viewports.
- **Unbounded Collections:** Home shelves, Movies/Shows/Watchlist/History grids, Episode lists, Ctrl+K results, Version/Track menus, and multi-release Changelogs scroll freely.

### Custom AMOLED Hairline Scrollbar (`wwwroot/glass.css`)

- **Track / gutter:** `background: transparent` (zero gray gutter on `#000000`; `::-webkit-scrollbar-button { display: none; }`).
- **Thumb at rest:** `4px` visual hairline (`8px` total width with `2px` transparent border + `background-clip: content-box`), `min-height: 28px`, pill radius `999px`, color `rgb(255 255 255 / 0.18)`.
- **Container hover:** Brightens to `rgb(255 255 255 / 0.40)`.
- **Thumb hover / active:** Widens cleanly to `6px` (`border-width: 1px`) in Glacial Cobalt (`rgb(96 186 255 / 0.85)` hover, `#60BAFF` active) with zero layout shift.
- **No overflow:** Automatically `0px` (completely hidden) whenever content fits inside its container.
- **Horizontal carousels (`.rooms`, `.row`, `.seasons`):** Keep `scrollbar-width: none` since horizontal shelves use explicit `.shelf-arrows` pagination.
- **High-contrast accessibility:** `@media (forced-colors: active)` restores Windows' native scrollbars (`scrollbar-width: auto; scrollbar-gutter: stable`).

---

## 5. Typography & Iconography (100% Local)

- **Typography:** Bundled local **Geist Variable** (`wwwroot/fonts/Geist-Variable.woff2` & `Geist-Italic-Variable.woff2`, SIL OFL 1.1; profile display fonts bundled under `wwwroot/fonts/profile/`).
  - Scale: Page/section titles `20px` (`600`/`650`), hero/onboarding titles `28px`/`32px` (`600`/`650`), controls & body `13px` (`400`/`500`), metadata & labels `12px` (`400`/`500`).
  - `font-variant-numeric: tabular-nums` on playback clocks, seek peek times, durations, ratings, codes, and cache/version figures.
- **Iconography:** Bundled local inline SVG paths (`wwwroot/icons.js`, `setup/page/setup.js`, Tabler MIT paths at `1.5` / `1.875` stroke weight, plus local `logo.svg` / `mark.svg`).
- **Privacy Guarantee (`PRIVACY.md`):** Zero third-party font CDNs, zero external icon kits, and zero external art requests; every asset is served locally from the app package or the user's configured Jellyfin server via `Egress`.
