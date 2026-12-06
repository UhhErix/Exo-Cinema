# Exo Cinema Design System

Exo Cinema 2.0 is a Native Rust Rune app: the interface (`exo-cinema-ui.exe`) and Setup (`exo-cinema-setup.exe`) are drawn on `native-ui/crates/exo-kit/`. There is no HTML page and no WebView2 anywhere in Exo Cinema. It shares Exo Launcher's **True `#000000` AMOLED Obsidian Void** palette, 11-theme accent system, quiet borderless surfaces, adaptive liquid glass, and critically-damped motion. Every visual asset is compiled into the executable, so nothing is fetched for the look.

## Source of Truth

| Area | Files |
| --- | --- |
| 11 AMOLED themes & contrast invariants | `native-ui/crates/exo-kit/src/theme.rs` |
| Palette, type, motion and control tokens | `native-ui/crates/exo-kit/src/tokens.rs`, `native-ui/crates/exo-kit/src/motion.rs` |
| Adaptive backdrop glass & GPU video rects | `native-ui/crates/exo-kit/src/glass.rs`, `src/ExoCinema/Shaders/exo-glass.glsl` |
| Component theming (`rune-kit`) | `native-ui/crates/exo-kit/src/ui_theme.rs` |
| Icons (672 SVGs) and brand marks | `native-ui/crates/exo-kit/assets/icons/`, `tools/gen-icons.mjs`, `native-ui/crates/exo-kit/src/{icons.rs,brand.rs}` |
| Bundled fonts | `native-ui/crates/exo-kit/assets/fonts/` |
| Home, catalog, details, watch, search | `native-ui/crates/exo-cinema-ui/src/{home,catalog,detail,watch,search_palette}.rs` |
| Player and its chrome | `native-ui/crates/exo-cinema-ui/src/{player,player_tracks,player_stats,video_sync}.rs` |
| Settings, sign-in, onboarding, profile | `native-ui/crates/exo-cinema-ui/src/{settings,settings_account,signin,onboarding,profile}.rs` |
| Setup installer window | `native-ui/crates/exo-cinema-setup/` |
| Behaviour & visual checks | `native-ui/crates/exo-kit`, `native-ui/crates/exo-cinema-ui/src/cinema_proof.rs`, `tests/*.test.mjs` |

---

## 1. True `#000000` AMOLED Palette & 11 Themes

Every resting page sits on true `#000000` OLED-off black (`BG`). Depth comes from quiet tonal contrast, spacing, and typography rather than grey slabs or outlined boxes.

Exo Cinema shares Exo Launcher's 11-theme picker (`Settings › General`, synced across PCs via `setting/theme`):

- **Black (default):** pure `#000000` monochrome void with crisp white accents.
- **10 accent themes:** `Silver`, `Ember`, `Ice`, `Champagne`, `Acid`, `Ultraviolet`, `Mint`, `Rose`, `Amber`, `Teal` — each paired with matched subtle dark surfaces and AA-verified text/control contrast (`theme.rs` tests).
- Semantic status colours (`good`, `warn`, `bad`) stay clear of every theme accent.

---

## 2. SPEC-4 Top Bar, Quiet Surfaces & Adaptive Glass

- **SPEC-4 Top Bar:** borderless ghost Search icon on the left (no `Ctrl+K` keycap, no bordered box), quiet room labels centered (`Home`, `Movies`, `Shows`, `Watch`), Tools and window controls on the right, no wordmark on minimal routes.
- **Quiet at rest:** poster rails and grids show sharp full-bleed art at rest (with subtle progress bars on Continue Watching and native tooltips on hover) — zero resting text tables, zero poster frames, zero bordered rating pills. Hero backdrops request full sharp resolution up to 4K (`3840 px`) for 1440p+ OLED displays.
- **Command Search (`Ctrl+K`):** floating `640 px` sheet with a `40 px` search input, recent items when empty, compact `40 px` result rows with thumbnails, and no hint paragraphs.
- **Glass only over media:** `exo-kit/src/glass.rs` applies `backdrop_blur`/`backdrop_saturate` over live artwork and shuts blur off over pure `#000000` chrome, in `solid` material mode, or while a game is running (`game_running`). Over live video playback, `src/ExoCinema/Shaders/exo-glass.glsl` blurs priority-ordered OSD shapes on the GPU inside `libmpv` and clears automatically when the OSD auto-hides or the window is hidden/minimized.

---

## 3. Motion

Spring pairs live in `motion.rs` and `tokens.rs` (`SPRING_PRESS`, `SPRING_QUICK`, `SPRING_MOVE`, `SPRING_BASE`, `SPRING_FLIGHT`): critically damped, zero overshoot, driven at display refresh rate. Synced `reduced_motion` disables travel and looping animations (`set_motion_reduced`).

---

## 4. Typography & Iconography (100% Local)

- **Typography** (`tokens.rs`, `install_embedded_fonts()`): bundled local **Allo Variable** (`Allo Variable`, `'ROND' 40` for UI text and subtitles), **Hubot Sans Expanded SemiBold** (`Hubot Sans Expanded` for display/hero titles), and **Mona Sans Mono** (`Mona Sans Mono` Regular/Medium for tabular playback clocks, durations, stats, and codes). All are SIL OFL 1.1, compiled into `exo-cinema-ui.exe` and `exo-cinema-setup.exe`.
- **Iconography** (`icons.rs`, `tools/gen-icons.mjs`): Exo's own 0.5 px-snapped **672-SVG** icon set (20 px masters + 16 px optical variants + filled twins, including Cinema's `tv`, `fullscreen-exit`, and `volume-off` glyphs) with `weighted()` stroke normalization, verified at 8× rasterization in CI (`node tools/gen-icons.mjs --verify`), plus Exo Cinema's ticket brand mark (`brand.rs`).
- **Privacy** (`PRIVACY.md`): zero third-party font CDNs, zero external icon kits, and zero external artwork requests.