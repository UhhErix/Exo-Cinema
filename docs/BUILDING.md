# Building Exo Cinema

Exo Cinema is source-available: you may build it to check it against the official release (see [LICENSE](../LICENSE)).

## What it's made of

- `src/ExoCinema`: the headless host, a .NET 11 Win32 app (`ExoCinema.exe`) with no window of its own.
  - `Host/`: the named-pipe server that speaks `contracts/cinema-host-v1.json`, and the window that hosts the Rune UI.
  - `Mpv/`: libmpv through its C API, drawing the picture under the UI.
  - `Shaders/ArtCNN/` contains the optional video upscaler. Subtitle positioning uses libmpv’s `sub-pos` property.
  - `Library/`, `Jellyfin/`: the server's rows, pictures and playback reports.
  - `Net/`: where Exo Cinema may connect (`Egress`), the look at a film's link (`StreamProbe`), IPv6 first for those links.
  - `Watch/`, `Sync/`: Exo Watch, and the settings this PC keeps, with the item store they use.
- `native-ui/`: the Native Rust Rune workspace.
  - `crates/exo-cinema-ui`: the app window (`exo-cinema-ui.exe`): Home, catalog, details, watch, player chrome, settings, sign-in, onboarding.
  - `crates/exo-cinema-setup`: the native Rust Rune Setup installer window (`ExoSetup.exe`), sharing `exo-kit`.
  - `crates/exo-kit`: Exo Launcher's UI kit, a verbatim copy kept in step by `node tools/sync-exo-kit.mjs`: tokens, materials, motion, the generated Exo icon set (plus Cinema's own TV and exit-fullscreen icons) and the bundled Exo Launcher Sans, Exo Launcher Mono and Big Shoulders fonts (OFL).
  - `crates/cinema-rpc`: the typed non-blocking named-pipe client for the host.
- `lib/mpv`: where `libmpv-2.dll` goes (`SOURCE.txt` says which build and its hash). It isn't in the repository.
- `setup/` and `tools/`: Exo Setup build script (`setup/build.ps1` builds `exo-cinema-setup` and joins the NSIS payload engine) and release scripts. There is no WebView2 in the app or installer.

## Requirements

- Windows 11 x64.
- The .NET SDK pinned in `global.json` (.NET 11).
- A current stable Rust toolchain for the MSVC target; the UI pins Rune to the `UhhErix/rune` fork (`native-ui/Cargo.toml`), the same commit as Exo Launcher and Exo Browser; Cargo fetches it like any Git dependency.
- For the installer: NSIS 3.13.
- Node 24 for `tools/*.mjs` and `tests/*.test.mjs`.
- libmpv: zhongfly's LGPL build named in `lib/mpv/SOURCE.txt`, from <https://github.com/zhongfly/mpv-winbuild/releases>. Put its `libmpv-2.dll` in `lib/mpv` and check its SHA-256 against `SOURCE.txt`.

## Build and run

```powershell
dotnet build src/ExoCinema/ExoCinema.csproj -c Release -p:Platform=x64
cargo build --release --manifest-path native-ui/Cargo.toml --bin exo-cinema-ui --locked
.\src\ExoCinema\bin\x64\Release\net11.0-windows\win-x64\ExoCinema.exe
```

The host starts the Rune UI from `exo-cinema-ui.exe` beside it. `pwsh -NoProfile -File tools/Build-Cinema.ps1` does both steps, assembles the publish folder and can smoke the headless host pipe (`-Smoke`).

`EXO_CINEMA_DATA` points a copy at its own data folder, so it doesn't touch your installed Exo Cinema's sign-ins and settings. The tests set it themselves (`tests/ExoCinema.Tests/TestData.cs`).

## Icons

Generate the shared control icons and the Cinema app icons from source.

```powershell
npm ci --prefix tools
node tools/gen-icons.mjs
node tools/gen-icons.mjs --verify
node native-ui/crates/exo-kit/tools/app-icons.mjs
node native-ui/crates/exo-kit/tools/app-icons.mjs --check
```

The UI embeds the control icons from `native-ui/crates/exo-kit/assets/`. The shared generator writes Cinema artwork and all 21 Windows icon sizes. Use `--check` to verify the generated assets and Rune marks. After packaging, compare the embedded icon bytes with the source ICO from PowerShell.

```powershell
./native-ui/crates/exo-kit/tools/Test-AppIcons.ps1 -Icon src/ExoCinema/Assets/ExoCinema.ico -Binary out/release/payload/ExoCinema.exe, out/release/payload/exo-cinema-ui.exe, artifacts/ExoCinema-Setup.exe
```

## Tests

```powershell
dotnet test --project tests/ExoCinema.Tests -c Release -p:Platform=x64
cargo test --workspace --locked --manifest-path native-ui/Cargo.toml
cargo clippy --workspace --all-targets --locked --manifest-path native-ui/Cargo.toml -- -D warnings
node --test tests/
node tools/check-comments.mjs
```

## The installer

```powershell
.\tools\Build-Release.ps1
```

It publishes the host (Release, trimmed, ReadyToRun), builds the Rune UI, checks every file into a payload manifest (`tools/installer/Verify-Payload.ps1`), refuses any legacy WinUI or WebView2 binary in the payload, builds Exo Setup and writes `artifacts\ExoCinema-Setup.exe`, its `.sha256` and the release's `whats-new.json` from `native-ui/crates/exo-cinema-ui/assets/whats-new.json`.
