# Exo Cinema Design System

Exo Cinema 2.0 is a Native Rust Rune app: the interface is drawn by `exo-cinema-ui.exe` from `native-ui/crates/exo-cinema-ui/`, on tokens from `native-ui/crates/exo-kit/`. There is no HTML page and no WebView2 in the app. It shares Exo Launcher's **True #000000 AMOLED Obsidian Void** palette, borderless quiet surfaces, adaptive liquid glass and critically-damped motion. Every visual asset is compiled into the executable, so nothing is fetched for the look.

## Source of Truth

| Area | Files |
| --- | --- |
| Palette, type, motion and control tokens | `native-ui/crates/exo-kit/src/tokens.rs` |
| Liquid glass policy and fills | `native-ui/crates/exo-kit/src/glass.rs` |
| Component theming | `native-ui/crates/exo-kit/src/ui_theme.rs` |
| Icons and brand marks | `native-ui/crates/exo-kit/src/icons.rs`, `native-ui/crates/exo-kit/assets/brand/` |
| Bundled fonts | `native-ui/crates/exo-kit/assets/fonts/` |
| Home, catalog, details, watch | `native-ui/crates/exo-cinema-ui/src/{home,catalog,detail,watch,search_palette}.rs` |
| Player and its chrome | `native-ui/crates/exo-cinema-ui/src/player.rs`, `src/ExoCinema/Shaders/exo-glass.glsl` |
| Settings, sign-in, onboarding, profile | `native-ui/crates/exo-cinema-ui/src/{settings,signin,onboarding,profile}.rs` |
| Behaviour checks | `native-ui/crates/exo-kit` unit tests, `tests/*.test.mjs` |

---

## 1. True #000000 AMOLED palette

Every resting surface is true `#000000`: the window, rows, cards, panels, sheets and dialogs. Depth comes from a 1px hairline ladder and fill appears only on interaction, never at rest (`tokens.rs`).

| Role | Token | Value |
| --- | --- | --- |
| Void canvas and resting surfaces | `BG`, `BG_VOID`, `surface_*` | `#000000` |
| Primary ink | `FG` | near-white `#E2E3E9` |
| Secondary ink | `fg_secondary()` | `#D0D2D9` |
| Muted ink | `fg_muted()` | `#B0B3BC` |
| Faint ink | `fg_faint()` | `#858892` |
| Ink on a primary fill | `PRIMARY_FG` | `#000000` |

| Semantic role | Token | Value |
| --- | --- | --- |
| Primary accent (Glacial Cobalt) | `accent()` | `#60BAFF` |
| Accent hover | `accent_hover()` | `#82CAFF` |
| Positive / active switch | `good()` | `#3AD992` |
| Warning | `warn()` | `#FBC24E` |
| Destructive / error | `bad()` | `#FF7575` |

Accent fills are `accent().alpha(0.14)` and accent borders `accent().alpha(0.34)`; `good()`, `warn()` and `bad()` pair with the same two tints. Contrast is asserted in `tokens.rs` tests (accent on a card surface is at least 9:1).

The accent is the one place a theme changes: the default is Glacial Cobalt, and every surface above it stays true `#000000`. Theme accents are token values, not per-page stylesheets.

---

## 2. Borderless quiet surfaces and liquid glass

- **Hairlines, not slabs.** Cards, rows, pills and dialogs carry a 1px rim (`control_border()`, `border_elevated()`) and no resting fill. Hover and press add `rgb(255 255 255 / 0.065)` and `0.105`; selection adds `0.12`.
- **Glass only over media.** `native-ui/crates/exo-kit/src/glass.rs` defines `ExoGlass` (`Bar`, `Menu`, `Popover`, `Panel`, `Sheet`, `Notice`, `Control`, `ClearMedia`, `Tinted`) and `GlassBackdrop`, which is `Black` over pure black chrome and `Media` only where chrome floats over artwork or video. Over black, glass renders solid `#000000` with its rim: zero blur passes.
- **No fake depth.** No drop shadows, no cursor-following spotlights, no press radial gradients.
- **Over live video** the host draws `src/ExoCinema/Shaders/exo-glass.glsl` on the graphics card inside libmpv. The UI sends rectangles through the contract's `glass` message (`contracts/cinema-host-v1.json`), and the shader blurs only inside them, so letterbox bars and fade-to-black frames stay pure `#000000`.
- **Accessibility overrides.** Solid material, more contrast and forced colours switch glass off and restore native scrollbars.

---

## 3. Motion

Spring and duration tokens live in `tokens.rs` (`SPRING_PRESS`, `SPRING_QUICK`, `SPRING_MOVE`, `SPRING_BASE`, `SPRING_FLIGHT`): critically damped, zero overshoot, driven from the UI thread at the display's refresh rate.

- Press scales to `0.97` and returns.
- Sheets, popovers, switches and notices travel on `SPRING_MOVE`; the player's chrome fades on `SPRING_FLIGHT`.
- Reduced motion (the synced Exo preference) removes travel and looping animation; a hidden or unfocused window pauses loops.

---

## 4. Bounded views

- **Settings** lays out compact rows so every tab (Account, Playback, Jellyfin, Storage, About) fits at `1280x800`, `1440x900` and `1920x1080` without scrolling at rest.
- **Sign-in, onboarding, account offer, update offer** fit a `460x520` window.
- **Collections** (Home shelves, grids, episode lists, search results, track menus, changelogs) scroll freely with the AMOLED hairline scrollbar: a 4px thumb at rest, Glacial Cobalt on hover, hidden when content fits.

---

## 5. Typography, icons and privacy

- **Typography** (`tokens.rs`, `FONTS`): bundled local **Geist Variable** (display), **Inter Variable** (text; `FONT_FAMILIES = ("Inter Variable", "CommitMono")`) and **Commit Mono** (tabular figures, clocks, codes). All are SIL OFL 1.1, loaded from `native-ui/crates/exo-kit/assets/fonts/` and compiled into `exo-cinema-ui.exe`.
  - Scale: page and section titles `20px` (`600`/`650`), hero and onboarding titles `28px`/`32px`, controls and body `13px` (`400`/`500`), metadata and labels `12px`. The user's text scale clamps to `0.75-1.5` (`set_text_scale`).
  - Tabular figures on playback clocks, seek times, durations, ratings and cache sizes.
- **Iconography** (`icons.rs`): inline SVG shapes from the **Keyline** and **Phosphor** sets (MIT, licences in `native-ui/crates/exo-kit/assets/`), plus Exo's own marks (`logo.svg`, `mark.svg`, the cinema ticket mark). Icons are vectors drawn by Rune, so they stay crisp at any DPI; no icon font and no network request.
- **Privacy** (`PRIVACY.md`): no font CDN, no icon kit, no external art. Artwork comes from the Jellyfin server through the host's `Egress` checkpoint.
