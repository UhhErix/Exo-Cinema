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
