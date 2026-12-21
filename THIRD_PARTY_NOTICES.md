# Third-party notices

Exo Cinema's first-party source is [MIT licensed](LICENSE). The installer also carries the components below, each under its own license. Nothing here changes those licenses; where a license needs its full text, the text ships with the app in `app\licenses` or is included here.

## libmpv (the player)

Exo Cinema plays video with libmpv, installed as `app\libmpv-2.dll`, a separate library you may replace with your own build of libmpv (see [LICENSE](LICENSE)).

| Component | Version | License | Source |
| --- | --- | --- | --- |
| mpv, by the mpv developers | v0.42.0-dev (git-af46702b05) | LGPL-2.1-or-later | <https://github.com/mpv-player/mpv/tree/af46702b05> |
| FFmpeg, by the FFmpeg developers (built in) | git-0fdbea2f6 | LGPL-3.0-or-later | <https://github.com/FFmpeg/FFmpeg/tree/0fdbea2f6> |
| libplacebo, libass and the other libraries the build links in | as built | each LGPL-compatible, as listed by the build | <https://github.com/shinchiro/mpv-winbuild-cmake#information-about-packages> |

The library is zhongfly's LGPL build of libmpv, release `2026-12-19-af46702b05`, file `mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z` (SHA-256 `cf0c240d16cb0c0761c700e9f1ba0a93f0722b77e2241b6521c1cd625665d069`), made by the scripts at <https://github.com/zhongfly/mpv-winbuild> with mpv built with `-Dgpl=false` and FFmpeg without its GPL parts. Exo Cinema uses it unmodified. Its license texts ship in `app\licenses`: `LGPL-2.1.txt`, `LGPL-3.0.txt` and `GPL-3.0.txt` (which LGPL 3 builds on). Its source is at the links above; for help getting it, open an issue at <https://github.com/UhhErix/Exo-Cinema/issues>.

## Built into Exo Cinema

| Component | License | Source |
| --- | --- | --- |
| .NET runtime, by the .NET Foundation and contributors | MIT | <https://github.com/dotnet/runtime> |
| Rune UI toolkit (`UhhErix/rune` fork) | MIT / Apache-2.0 | <https://github.com/UhhErix/rune> |
| mimalloc (`mimalloc` / `libmimalloc-sys`, global allocator in `exo-cinema-ui.exe`) | MIT | <https://github.com/microsoft/mimalloc> |
| Exo Launcher Sans and Exo Launcher Mono (modified Katagami Sans/Mono, derived from Inter) | SIL Open Font License 1.1 (`native-ui/crates/exo-kit/assets/fonts/OFL.txt`) | <https://github.com/UhhErix/Exo-Launcher> |
| Noto Sans SC Regular by Adobe (Noto Sans CJK) | SIL Open Font License 1.1 (`native-ui/crates/exo-kit/assets/fonts/LICENSE-NotoSansCJK.txt`) | <https://github.com/notofonts/noto-cjk> |
| ArtCNN shaders C4F32_DS and C4F16_DS, by João Chrisóstomo and Kacper Michajłow (changed only in when they run, marked `Exo_Supersample_`) | MIT (`app\Shaders\ArtCNN\LICENSE`) | <https://github.com/Artoriuz/ArtCNN> |

The installer is made with NSIS (zlib/libpng license, <https://nsis.sourceforge.io>).

## The MIT License

The .NET runtime (Copyright (c) .NET Foundation and Contributors) and ArtCNN shaders are under the MIT License:

```text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```