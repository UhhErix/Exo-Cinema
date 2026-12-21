<p align="center"><img src="docs/media/logo.png" alt="Exo Cinema" width="88"></p>
<h1 align="center">Exo Cinema</h1>
<p align="center"><strong>The films and shows on your Jellyfin server, in Exo's pure #000000 AMOLED look, with a native player built on libmpv for Windows 11.</strong></p>
<p align="center"><strong>Beta 0.1.0</strong> · Windows 11 x64 · native, no WebView2</p>

<p align="center">
  <a href="https://getexo.app/download/cinema"><strong>Download for Windows 11</strong></a>
  · <a href="https://getexo.app">Website</a>
  · <a href="https://discord.gg/44mXWhaHP4">Discord</a>
  · <a href="CHANGELOG.md">Changelog</a>
  · <a href="PRIVACY.md">Privacy</a>
  · <a href="SECURITY.md">Security</a>
  · <a href="LICENSE">License</a>
</p>

![Exo Cinema Home with Continue watching, Up Next and Next episodes](docs/media/beta-home.jpg)

## Download

Download the current installer from [getexo.app/download/cinema](https://getexo.app/download/cinema). GitHub release assets will be published in [Exo Cinema Releases](https://github.com/UhhErix/Exo-Cinema/releases); [RELEASES.md](RELEASES.md) records the local installer version and checksum.

| File | Where | SHA-256 |
| --- | --- | --- |
| [ExoCinema-Setup.exe](https://getexo.app/download/cinema) | [getexo.app/download/cinema](https://getexo.app/download/cinema) | [updates.getexo.app/v1/cinema/latest](https://updates.getexo.app/v1/cinema/latest), under `checks.setup.sha256` |

**Requirements:** Windows 11 x64. Exo Cinema and Setup run natively (Native Rust Rune) with zero WebView2. It installs for your Windows user only, in `%LOCALAPPDATA%\ExoCinema\app`, with no administrator rights.

**Check your download.** The installer isn't code-signed yet, so Windows SmartScreen may warn the first time (choose **More info**, then **Run anyway**). Before you run it, check that its hash matches the one the table points to:

```powershell
Get-FileHash .\ExoCinema-Setup.exe -Algorithm SHA256
```

## Install

1. Download **ExoCinema-Setup.exe** (above) and check its hash.
2. Run it, choose **Install**, then **Open Exo Cinema**. The first run connects to your Jellyfin server; Home fills from the server as soon as you connect.
3. When a new version is out, Exo Cinema offers it as it opens: **Update now** downloads it, checks it and installs it over the one you have, and your sign-ins and settings stay. It never interrupts while it's open.

## What's built in

![Exo Cinema series page for Spare Me, Great Lord! with seasons and episodes](docs/media/beta-series.jpg)

- **Your Jellyfin server, in one sign-in:** connect with its address, username and password and it's your library: Home, Movies, Shows, search, the Watchlist, History and every title. Where you left off, what's played and your favorites live on the server, so other Jellyfin apps that report to it stay in step. It plays the original file, never a conversion. Exo Cinema plays from a Jellyfin server and nothing else: until you connect, every room is the sign-in.
- **Everything you watch, in its rows:** Continue watching, Next up, Airing soon and your Watchlist on Home; History by day; Movies and Shows as grids that grow as you scroll; Ctrl+K searches the server as you type.
- **Kept from earlier builds:** if you used an earlier build when Exo Cinema played from other sources, the Watchlist and History it kept are still there, each title by its name; press one to find it on your server.
- **A native player:** mpv draws the picture with hardware decoding, HDR and Dolby Vision tone mapping and high-quality scaling, at the video's own frame rate.
- **HDR for films, automatic:** a film or show with an HDR picture switches its screen to HDR while it plays and back after, with no setting, and stays on through a change to the next HDR episode that starts within ten seconds. _Checked in code only._
- **One player dock over the picture:** title, play, the seek bar, tracks, playback readings, full screen and volume in one dock at the bottom, fading with the Bar when you leave it alone, so the picture is left on its own.
- **Pictures on the seek bar:** hover it to see the moment you'd jump to, drawn on the spot, and drag it as fast as you like.
- **The best version and tracks for you:** when the server has more than one version of a title, Play picks the best for your PC and connection (the chevron beside it lists them all), and the best recording in the language you'd expect, with full subtitles in yours when you need them.
- **The things you reach for:** audio and subtitle tracks remembered for each show, playback speed, Skip intro and Skip credits, and Up Next that plays the next episode on its own.
- **Steady over a slow link:** the player reads far ahead, waits for a few seconds of picture rather than stuttering, asks again when a host drops the film or goes quiet, and never holds the window while it waits.
- **Media keys and Windows' media controls:** play, pause and next from the keyboard with another window in front, and what's playing, with its poster, in Windows' media controls and Exo Launcher's Now Playing.
- **Light on your PC:** close to no CPU while idle or behind a game, and the picture's quality picked for your PC as it plays.
- **Exo Launcher's look:** the same window kit as Exo Launcher: pure #000000 AMOLED surfaces, the art as the stage, monochrome controls, the kit's embedded fonts and custom Exo icon set, and an opening that has Home ready when it lifts.

## The player

![Exo Cinema playing Training and Trolling from Spare Me, Great Lord! with the player dock over the picture](docs/media/beta-player.jpg)

- **Built on mpv.** libmpv decodes and draws into the window itself, under the interface, so the picture never passes through a web page: hardware decoding through Direct3D 11, mpv's high-quality scalers picked for your PC as it plays (lighter on integrated graphics, on battery, or when frames drop), and HDR and Dolby Vision tone mapped for your screen.
- **Anime redrawn by ArtCNN.** A neural network trained on drawn art redraws anime at up to 4K and shrinks it back to your screen: crisp lines, backgrounds with their texture. It was chosen on a picture bench against Anime4K and NVIDIA's upscaler, and it is built for your graphics card once, in the background.
- **AI upscaling on RTX cards.** A film or show smaller than your screen is enlarged by NVIDIA's RTX Video Super Resolution when it's switched on (Exo Launcher's PC > Display). Both upscalers step aside while a game runs. On a laptop with two graphics chips, the player draws on the faster one while it's plugged in.
- **Surround as it was mixed.** With an AV receiver or soundbar on HDMI, Dolby Atmos, DTS:X and the rest go to it untouched, so it plays their height channels, and its own volume sets the level. It steps aside while another app plays through it, a game runs or an Exo voice call is on.
- **Pictures on the seek bar.** Hover it for the moment you'd jump to, drawn on the spot by a second player kept out of sight.
- **A dock that follows the window, then leaves the picture alone.** The dock widens and narrows with the window, and the Skip pill and Up Next card share its right edge; in full screen the controls fade with the Bar, leaving only the picture.
- **Audio, subtitles and speed** live in one menu under the sliders button at the top right. A video starts on its best recording in the language you'd expect (Japanese for anime) with full subtitles in yours when the audio isn't; pick a language once and the show's next episodes start with it. Plain subtitles are drawn in Allo and rise above the controls while they show.
- **Skip intro and Up Next.** Openings and credits named in the file's chapters get a Skip button; near the end of an episode the next one counts down, and **Not now** stops it.
- **Keys you know:** Space or K to pause, arrows to seek and set the volume, J and L for ten seconds, F for full screen, M to mute, I for what's playing and how.

## Settings

- **General:** **Reduce motion**, **Pick a version** (**Best** to let Exo Cinema choose the version this PC plays best, or **Ask** to see them all), **Setup** to run the first run again for your server and privacy, and **Artwork cache** — the pictures and seek-bar pictures kept on this PC — with **Clear** to empty them.
- **Playback:** what the picture is doing (**Decoder**, **HDR**, **RTX upscaling**, **RTX Video HDR**), **Sharpen anime**, **Play next episode**, **Smooth motion**, **Volume** and **Start muted**. The picture's quality and hardware decoding themselves need no setting: Exo Cinema picks them for your PC.
- **Server:** which Jellyfin server you're connected to and who you're connected as, with **Reconnect** and **Sign out**; signed out, your server's address, username and password, and **Connect**, which says whether it really worked.
- **About and privacy:** your version with **Check for updates** (**Install update** when one is ready), **Copy details**, **What's new**, **Licenses and source** and **Help**; then **Privacy**: **Crash reports** and **Diagnostic logs**, both off until you turn them on, **What's sent**, **Delete my data**, and the privacy policy.

## How it works

Exo Cinema is a native Windows 11 app built like Exo Launcher: a headless .NET host that owns the library, the network and the player, and a Native Rust Rune window (`exo-cinema-ui.exe`) drawn over it. The picture comes from libmpv, which draws straight into the window; no web page and no WebView2 sit between them.

- **Its own interface:** Exo Cinema's window, drawn by Rune from assets compiled into it, not from the web. Everything it shows, pictures included, comes through the host.
- **Your server, directly:** Exo Cinema asks your Jellyfin server itself and plays the file from it, or from where the server says the file is kept. There is no Exo server in between.

## Privacy and safety

- **No ads and no usage tracking.** What you watch is between this PC and your Jellyfin server; none of it goes to Exo. Crash, freeze and error reports are off until you turn them on in Settings > About and privacy > Crash reports, then stripped of addresses, titles, file names and names ([what each holds](PRIVACY.md)).
- **What leaves your PC** is what watching needs: requests to your Jellyfin server (for what you open and play) and to where it keeps a file, reports when something breaks and you have turned them on, and the update check as Exo Cinema opens (Exo's update address, `updates.getexo.app`, and nothing else). The [privacy policy](PRIVACY.md) lists every destination and what is sent.
- **Your Jellyfin sign-in stays on this PC.** The password is never kept; the server's token is sealed with Windows' data protection and, like the server's address, is never written to the log.
- **Nothing but your server.** Exo Cinema asks no public catalog and no picture or lookup service: every film, show and picture comes from the server you signed in to.
- **Found a security problem?** Report it privately at [getexo.app/help](https://getexo.app/help), not in public. See [SECURITY.md](SECURITY.md).

The screenshots above show *Spare Me, Great Lord!* from a personal Jellyfin library; bring your own server and media.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md), and join the [Exo Discord](https://discord.gg/44mXWhaHP4).

## Build and test

Use a Windows 11 x64 development machine with the .NET SDK pinned in [global.json](global.json) (.NET 11), a current stable Rust toolchain for the MSVC target, Node 24 for the tooling, and `libmpv-2.dll` from the LGPL build named in [lib/mpv/SOURCE.txt](lib/mpv/SOURCE.txt) placed in `lib/mpv` (it is not in the repository). See [docs/BUILDING.md](docs/BUILDING.md) for the full toolchain, installer and icon steps.

From the repository root:

```powershell
dotnet build src/ExoCinema/ExoCinema.csproj -c Release -p:Platform=x64
cargo build --release --manifest-path native-ui/Cargo.toml --bin exo-cinema-ui --locked
.\src\ExoCinema\bin\x64\Release\net11.0-windows\win-x64\ExoCinema.exe
```

`pwsh -NoProfile -File tools/Build-Cinema.ps1` runs both build steps, assembles the publish folder and can smoke the headless host pipe with `-Smoke`.

Tests:

```powershell
dotnet test --project tests/ExoCinema.Tests -c Release -p:Platform=x64
cargo test --workspace --locked --manifest-path native-ui/Cargo.toml
cargo clippy --workspace --all-targets --locked --manifest-path native-ui/Cargo.toml -- -D warnings
```

## License

Exo Cinema's first-party source is available under the [MIT license](LICENSE).

**Open-source parts that ship with Exo Cinema** keep their own licenses, and their source is public:

- [libmpv](https://github.com/mpv-player/mpv) (LGPL), the player, with [FFmpeg](https://github.com/FFmpeg/FFmpeg) (LGPL) inside it. It ships as its own file you may replace with your own build.
- [ArtCNN](https://github.com/Artoriuz/ArtCNN) (MIT), the anime upscaler's network, as mpv shaders.

Every bundled library, font and tool is listed in [Third-party notices](THIRD_PARTY_NOTICES.md).

**Not affiliated.** Exo Cinema is independent and not affiliated with or endorsed by the Jellyfin project, the mpv or FFmpeg projects, Microsoft, or any service it works with. Their names and logos belong to their owners.

## Also from Exo

- **[Exo Launcher](https://getexo.app/launcher)** — every game store, Discord, music, captures and mouse in one app
- **[Exo Browser](https://getexo.app/browser)** — private browser with Exo Shield and Exo Vault built in
- **[getexo.app](https://getexo.app)** — Exo's site and downloads
- **[Exo Discord](https://discord.gg/44mXWhaHP4)** — news, help and talk with other users

---

[Website](https://getexo.app) · [Help](docs/HELP.md) · [Ask or report a problem](https://getexo.app/help) · [Discord](https://discord.gg/44mXWhaHP4) · [Support development](https://www.buymeacoffee.com/UhhErix)

© 2026 Erix.
