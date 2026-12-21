# Planned GitHub releases

Publish the 64-bit Windows 11 installer as a [release asset](https://github.com/UhhErix/Exo-Cinema/releases), not in Git.
`tools/Build-Release.ps1` stamps the row below with each build's version, byte size and SHA-256. Until the beta has been built, the row says so instead of naming a verified installer.

| App | Version | Release asset | Bytes | SHA-256 |
| --- | --- | --- | ---: | --- |
| Exo Cinema | 0.1.0 | `ExoCinema-Setup.exe` | 89,008,629 | `f41b9fa3893c3ffa2244ca929c79709e4f8e07ba2de7ac6155f206fdc227acfc` |

Verify the installer with `Get-FileHash -Algorithm SHA256 <path>` in PowerShell.
The existing in-app update endpoint stays unchanged until a compatible cutover is verified.

## Discord announcements

Publish the matching version and its release notes to the Cloudflare update mirror before
publishing a stable `vMAJOR.MINOR.PATCH` release on GitHub. GitHub then calls the existing
Cloudflare announcer, which skips duplicate posts. If the mirror wasn't ready, rerun
the failed announcement job after publishing to Cloudflare.

Beta 0.1.0 is the exception: publish tag `v0.1.0-beta` as a GitHub prerelease titled
`Exo Cinema Beta 0.1.0`. The announcement workflow skips prereleases, so no Discord post is
expected for it. `VERSION` stays plain `0.1.0` — only the app and Setup show the
beta word.

Tag a commit that includes the announcement workflow. Publish through the GitHub UI
or use a GitHub App or personal access token in automation.
Publishing with the default Actions `GITHUB_TOKEN` does not trigger this workflow.
