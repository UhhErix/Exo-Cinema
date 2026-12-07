# Exo Cinema — agent instructions

Exo Cinema plays the films and shows on your Jellyfin server in Exo's look, on Windows 11 x64: a headless .NET 11 host (`ExoCinema.exe`) for the library, the network and libmpv drawing the picture, and the Native Rust Rune interface (`native-ui/`, `exo-cinema-ui.exe`) over it. There is no WebView2 in the app. [`docs/BUILDING.md`](docs/BUILDING.md) maps the source; read it before changing anything.

## Rules

- Jellyfin only: the library, its pictures and playback reports come from the one server you signed in to. No other sources, catalogs or picture hosts.
- Every place Exo Cinema connects goes through `src/ExoCinema/Net/ExoHttp.cs` (`ExoHttp.Create` / `ExoHttp.CreateInvoker`) and `src/ExoCinema/Net/Egress.cs`; raw `new HttpClient(...)` and `Process.Kill` are build errors via `BannedSymbols.txt`. Each fixed destination is named in `PRIVACY.md` (`EgressTests` checks). A new host needs both.
- No secrets, tokens, server addresses or user names in commits. Test data stays synthetic (`SECURITY-SCRUB.md`).
- No new prose comments in code: new/cleaned files allow 0 prose comments and legacy files follow the shrinking ratchet enforced by `node tools/check-comments.mjs` (`tools/comments-ratchet.json`).
- The look is Exo Launcher's: `native-ui/crates/exo-kit/` is the Launcher's kit, and `docs/DESIGN.md` says where the rules live and what Cinema adds. Words in the app are plain and short; no hint lines under controls.
- `libmpv-2.dll` is not in the repository; `lib/mpv/SOURCE.txt` names the build and its hash.

## Build and test

From the repository root (the .NET SDK is pinned in `global.json`):

```powershell
dotnet build src/ExoCinema/ExoCinema.csproj -c Release -p:Platform=x64
dotnet test --project tests/ExoCinema.Tests -c Release -p:Platform=x64
cargo test --workspace --locked --manifest-path native-ui/Cargo.toml
cargo clippy --workspace --all-targets --locked --manifest-path native-ui/Cargo.toml -- -D warnings
node tools/gen-icons.mjs --verify
node --test tests/
node tools/check-comments.mjs
```

For cached Release publishing and headless smoke checks, run `pwsh -NoProfile -File tools/Build-Cinema.ps1 -Smoke`.

`EXO_CINEMA_DATA` points a copy at its own data folder so it never touches an installed Exo Cinema; the tests set it themselves (`HostMode.TestRun` / `HostMode.IsDisposable`).

## Verify and ship

- Every CHANGELOG entry ends with how it was checked, in italics: seen on screen, which tests cover it, or code only. Unsure means code only.
- Playback needs a Jellyfin server and a real screen. If you did not play the change against a server, mark the entry as checked in tests or code only and say so in the PR.
- Releases: `tools/Build-Release.ps1` writes `artifacts\ExoCinema-Setup.exe`, its `.sha256` and `whats-new.json`; `RELEASES.md` records the version and checksum.

## Pull requests

One change per PR against `main`. Fill in the template: what changed and how it was tested, and say plainly what was not checked.

CI: `cinema-ci.yml` runs `node tools/check-comments.mjs`, `node --test tests/`, the icon verification, `dotnet test` and the Rune `cargo test`/`clippy` on every PR and push to `main`; `announce-release.yml` posts a published release to Discord.

## Reviews

Focus on correctness, security and privacy (a new network destination, a secret, a server address or user name in a commit or test) and the rules above. Skip formatting the compiler or analyzers already enforce.
