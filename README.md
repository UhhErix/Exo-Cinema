<p align="center"><img src="docs/media/logo.png" alt="Exo Cinema logo" width="88"></p>
<h1 align="center">Exo Cinema</h1>
<p align="center">A Windows 11 player for the films and shows on your own Jellyfin server.</p>
<p align="center">
  <strong>Not out yet.</strong>
  <a href="https://getexo.app/cinema">See what it does</a>
  · <a href="https://discord.gg/44mXWhaHP4">Join the Discord</a>
</p>

![Home in Exo Cinema, with a made-up series ready to resume](docs/media/home.jpg)

![The page of a made-up series with its episodes](docs/media/series.jpg)

![An episode playing, with the controls showing](docs/media/player.jpg)

## What it does

- **Your server.** Sign in with your name and password, or with Quick Connect. Exo Cinema doesn't come with any films or shows.
- **Original files.** It plays each file as it is. It never asks your server to convert it.
- **Three Home layouts.** Pick Tonight, Shelves or Library.
- **HDR.** It turns on HDR for an HDR film if your screen can show it. It turns HDR off again afterwards.
- **Sharper anime.** On a dedicated graphics card, it can redraw anime with ArtCNN.
- **Your languages.** Pick the audio and subtitles once. The show's next episodes use them.
- **Skip and carry on.** You can skip intros and credits when your server or the file marks them. The next episode starts by itself unless you stop it.
- **In step.** Your place, watched marks and favorites stay on your server. That way, other Jellyfin apps can use them.

## What it needs

- 64-bit Windows 11. It installs for your Windows user only. It doesn't need admin rights.
- A [Jellyfin](https://jellyfin.org) server you can sign in to.

## Privacy

Exo Cinema has no ads, no usage tracking and no Exo account. It only sends crash reports if you turn them on ([privacy page](https://getexo.app/privacy)).

## Build and test

The code here is older than the app described above. The newer code comes when the app is out.

You need 64-bit Windows 11, the .NET SDK named in [global.json](global.json), stable Rust (MSVC) and Node.js 24. Put `libmpv-2.dll` in `lib/mpv`. [SOURCE.txt](lib/mpv/SOURCE.txt) says which build to get.

Build and start it from the repository root:

```powershell
pwsh -NoProfile -File tools/Build-Cinema.ps1
.\src\ExoCinema\bin\x64\Release\net11.0-windows10.0.26100.0\win-x64\publish\ExoCinema.exe
```

Run the tests:

```powershell
dotnet test --project tests/ExoCinema.Tests -c Release -p:Platform=x64
cargo test --workspace --locked --manifest-path native-ui/Cargo.toml
cargo clippy --workspace --all-targets --locked --manifest-path native-ui/Cargo.toml -- -D warnings
```

[docs/BUILDING.md](docs/BUILDING.md) explains the code, the icons and the installer.

## License

Exo Cinema's own code is under the [MIT license](LICENSE). Parts made by others keep their own licenses:

- [mpv](https://github.com/mpv-player/mpv) plays the video, as the separate file `libmpv-2.dll`. It's under LGPL-2.1-or-later. You may replace the file with your own build.
- [FFmpeg](https://github.com/FFmpeg/FFmpeg), built into that file, is under LGPL-3.0-or-later.
- [ArtCNN](https://github.com/Artoriuz/ArtCNN) is under the MIT license.
- The fonts are under the SIL Open Font License 1.1.

The [third-party notices](THIRD_PARTY_NOTICES.md) list every part.

Exo Cinema isn't affiliated with Jellyfin, mpv or FFmpeg. Their names and logos belong to them.
