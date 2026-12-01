# Releases of the Rust apps

`.github/workflows/release.yml` builds the Windows, Linux and Android apps from
`app/universal`. The Apple apps are not part of it; they ship through Xcode
(see [building.md](building.md)). The macOS DMG for the same Release is built
and attached from the maintainer's Mac (see [macOS DMG](#macos-dmg)).

## Version

The `universal` entry of `app/version.json` is the single version source. Gradle
reads its `name` and `build` for `versionName` and `versionCode`, and the
`tabtool-core` build script exposes its `name` as `tabtool_core::VERSION`, which
the desktop and Android About screens and `tabtool-desktop --smoke` print. Bump
it with `cargo run -p xtask -- version bump <build|patch|minor|major>` before
tagging; `xtask` leaves the Apple `macos` and `ios` entries untouched.

## Tag release

Pushing a tag `v<name>` (for example `v1.0.0`) runs every platform and
publishes a GitHub Release:

```sh
git tag v1.0.0
git push origin v1.0.0
```

- The `plan` job fails when the tag is not `v` plus `universal.name` in
  `app/version.json`, so a tag can never ship a different version.
- The Android build must be signed: without the four
  `TABTOOL_ANDROID_KEYSTORE*` / `TABTOOL_ANDROID_KEY_*` secrets (see
  [android.md](android.md#ci)) the tag run fails instead of publishing a debug
  APK.
- The Release is created only after every build succeeds. Its notes are
  generated from the commits since the previous tag.

Release files:

| File | Contents |
|---|---|
| `tabtool-<version>-windows-x86_64.zip` | `tabtool.exe`, `LICENSE` |
| `tabtool-<version>-windows-aarch64.zip` | `tabtool.exe`, `LICENSE` |
| `tabtool-<version>-linux-x86_64.tar.gz` | `tabtool`, `LICENSE` |
| `tabtool-<version>-linux-aarch64.tar.gz` | `tabtool`, `LICENSE` |
| `tabtool-<version>-android.apk` | signed release APK (arm64-v8a, x86_64) |
| `tabtool-<version>-android.aab` | signed bundle for Google Play |
| `SHA256SUMS` | SHA-256 of every file above |

## macOS DMG

The Mac app outside the App Store is a Developer ID signed, notarized DMG. CI
does not build it: the project needs Xcode 27 and the Developer ID certificate
lives in the maintainer's keychain. Release steps:

```sh
xcrun notarytool store-credentials tabtool   # once; Apple ID, team, app-specific password
git tag v1.0.1 && git push origin v1.0.1
APPLE_NOTARY_PROFILE=tabtool ./scripts/app release
```

`release` builds the DMG while the tag run works, waits for that run with
`gh run watch`, uploads the DMG to the Release with `--clobber`, rewrites the
DMG line of `SHA256SUMS`, and pushes the regenerated cask to a fresh clone of
`shurco/homebrew-tap`. It is safe to run again: the DMG, its checksum line,
and the cask are replaced, and an unchanged cask is not committed. It needs
`gh` signed in with push access to both repositories. `./scripts/app dmg`
only builds the DMG.

`APPLE_TEAM_ID` and `APPLE_NOTARY_PROFILE` can also live in the gitignored
`.env`. The script archives with automatic signing, exports with
`method=developer-id`, puts `TabTool.app` and an `Applications` link into the
DMG, signs the DMG with the same Developer ID identity, notarizes it with
`notarytool --wait`, staples the ticket, and checks it with `spctl`. The DMG
name uses `macos.name` from `app/version.json`; keep it equal to
`universal.name` so the file matches the Release; `release` refuses to run when they differ. The app keeps the App Store
sandbox entitlements and has no updater.

`scripts/brew-cask` writes `Casks/tabtool.rb` into the
[shurco/homebrew-tap](https://github.com/shurco/homebrew-tap) checkout given as
its argument: the version from `macos.name`, the SHA-256 of the local DMG, and
a URL to the Release asset. It refuses a DMG without a stapled notarization
ticket. `release` calls it after the upload, so the cask never points at a missing
file. Users install with `brew install --cask shurco/tap/tabtool`; the cask
conflicts with an App Store copy already in `/Applications`.

## Manual build

Actions > Release > Run workflow builds the platforms ticked in the form
(Windows, Linux, Android; all on by default) from the selected branch. The
files stay as run artifacts and no Release is created. The version is
`<name>-<short commit>`, for example `1.0.0-9a5a428`. Android always produces
the debug APK and adds the signed APK and AAB when the secrets exist.

From the command line:

```sh
gh workflow run release.yml --ref <branch> -f windows=true -f linux=false -f android=true
```

GitHub shows the Run workflow button and accepts `gh workflow run` only once
`release.yml` is on the default branch.

## Build hosts

Every desktop target builds natively, so the smoke run checks the binary that
ships:

| Target | Runner |
|---|---|
| `x86_64-pc-windows-msvc` | `windows-2022` |
| `aarch64-pc-windows-msvc` | `windows-11-arm` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` |

The arm runners are free for public repositories. The Linux binaries need
glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36) and fontconfig; X11
or Wayland and xkbcommon are loaded at run time. The archives are unsigned: no
Authenticode signature on Windows, no installer and no `.desktop` entry on
Linux.
