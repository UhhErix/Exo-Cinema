# Exo Cinema design

Exo Cinema looks like Exo Launcher because it is drawn by the same kit. `native-ui/crates/exo-kit/` is a verbatim copy of the Launcher's, kept in step by `node tools/sync-exo-kit.mjs`, so the look has one source and this file does not repeat it.

## The source

| What | Where |
| --- | --- |
| The look: Stage, tokens, materials, type, motion, controls, grammar, UI copy | `apps/launcher/DESIGN.md` in the Exo Launcher repository, with the detail in `apps/launcher/.impeccable/design-full.md` |
| The rules an agent follows | `apps/launcher/AGENTS.md` here, and Exo Launcher's own `apps/launcher/AGENTS.md` |
| The kit itself | `native-ui/crates/exo-kit/src/` (tokens, material, art, button, controls, menu, slider, gallery), and `cargo run -p exo-kit --example exo_gallery` to see every component |

Every colour, size, radius, motion and type style comes from `exo-kit/src/tokens.rs`. Void `#070707` is the page, the palette is monochrome, the art carries the colour, and blur appears only over something (the picture, art, the bar over art).

## What Cinema adds

- **One room set:** Home, Movies, Shows and Watch, one title's page, and the player. There is no other source: every film, show and picture comes from the Jellyfin server you signed in to.
- **Settings as a sheet** over the room (`src/shell.rs` `settings_sheet`): the body is the Launcher's settings layout, four pages — General, Playback, Server, About and privacy.
- **First run** as four steps in one card: Welcome, Jellyfin, Privacy, Ready (`src/onboarding.rs`).
- **The player** (`src/player.rs`): libmpv draws the picture under the window, so the page is transparent; the controls are one dock at the bottom (title, play, scrub, tracks, playback readings, full screen, volume) and they appear and hide with the Bar, on the Bar's 2.5-second rule. Glass over live video is drawn by the player on the graphics card (`src/ExoCinema/Shaders/exo-glass.glsl`).
- **Setup** (`crates/exo-cinema-setup`) is the installer's window, drawn with the same kit and its own small step list.

## The room at any size

Cinema is watched on a laptop panel, a 4K television and everything between, so one set of measurements in `crates/exo-cinema-ui/src/shared_layout.rs` derives the page from the window instead of a table of breakpoints:

| Measure | Rule | 640 wide | 1280 | 1920 | 2560 | 3840 |
| --- | --- | --- | --- | --- | --- | --- |
| `gutter` | `(w * 0.01875).clamp(24, 72)` | 24 | 24 | 36 | 48 | 72 |
| `poster_w` | `(w * 0.10).clamp(132, 240)` | 132 | 132 | 192 | 240 | 240 |
| `wide_w` (Up Next, episodes) | `(w * 0.185).clamp(220, 420)` | 220 | 237 | 355 | 420 | 420 |
| `hero_h` | `max(w * 0.34, h * 0.52)`, capped at `h * 0.62` | 240 | 396 | 652 | 870 | 893 |
| `episode_cols` | `ceil((content + gap) / (620 + gap))` | 1 | 2 | 3 | 4 | 6 |

Shelves, grids, page heads, the settings sheet, the search sheet, the player dock and its two panels all read those numbers, and the collapse order is fixed: a caption keeps its ellipsis and tooltip at every size; the top bar drops the search words, then the profile, then the update badge, then shortens the room tabs; a hero below 340 tall loses its overview and its kicker and sets the title in the page-title size, keeping the actions; the version picker leaves a hero that small. Nothing is ever sized by a breakpoint, and `crates/exo-cinema-ui/src/layout_proof.rs` renders every screen at eleven sizes and sweeps the width in 80 px steps to prove it.

The composition follows the Apple TV app of tvOS 26 without using any of its pictures, icons, fonts or words: one scrolling Home with a full-bleed hero over its own artwork (kicker, title, metadata and 4K/HDR text chips, then Play, Info and a watchlist button), then 16:9 Up Next cards with a progress bar, then 2:3 poster shelves; top tabs for Home, Movies, Shows and Watch; a title page with the logo, chips, seasons, 16:9 episode cards, round cast portraits and More like this; a player with one dock, a wide scrubber, a tracks panel and a next-episode card.

The pieces that the rest of the suite could want are written as `shared_art.rs`, `shared_hero.rs`, `shared_layout.rs` and `shared_shelf.rs` inside this crate, so they can move into `exo-kit` unchanged when a second application needs them.
