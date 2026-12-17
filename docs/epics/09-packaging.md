# Epic 09 — Packaging & distribution

**Status:** validating (waiting for secrets and the first release)

## Goal
Installable builds for macOS and Linux.

## Scope
In:
- **Versioning:** semantic versioning, one version for the workspace (Cargo),
  frontend (`package.json`) and app bundle; a `just` recipe bumps it, CI checks
  they agree and that a release tag matches
- **Release automation (GitHub Actions):** pushing a tag `vX.Y.Z` builds the
  packages and publishes a GitHub Release with them and their checksums
- **Linux:** `.deb` (built on an older Ubuntu for wide glibc compatibility) and an
  **AUR** package `querymoon-bin` (built from the release `.deb`)
- **macOS:** no Apple developer account, so no notarization. The `.app` is
  ad-hoc signed (required to run on Apple Silicon) as a universal binary
  (Apple Silicon + Intel), installed through a **Homebrew cask** in a tap; the
  cask removes the quarantine flag so Gatekeeper does not block the unsigned app
- **Updates** through the package manager / brew (no in-app updater)
- Neovim: a dependency where the format allows it with the right version (AUR,
  brew); the `.deb` only recommends it, since Debian/Ubuntu ship versions older
  than 0.13. The app already explains a missing or too old Neovim. README covers
  installation

Out:
- Signing/notarization with an Apple developer account (none available)
- In-app updater
- Other formats (AppImage, rpm, Flatpak) → backlog

## Slices
1. **Versioning** — single version, `just version X.Y.Z`, consistency check in CI.
2. **Bundles** — deb settings, macOS universal + ad-hoc signing; local build
   recipes.
3. **Release workflow** — tag → build (Linux deb, macOS universal) → GitHub Release
   with checksums.
4. **Homebrew cask & AUR package** — templates in the repo, publish jobs in the
   release workflow (run only when their secrets exist).
5. **Docs** — install instructions, how to release.

## Progress
- [x] Slice 1 — Versioning
- [x] Slice 2 — Bundles
- [x] Slice 3 — Release workflow
- [x] Slice 4 — Homebrew cask & AUR package
- [x] Slice 5 — Docs

## Validation
Done: `.deb` built locally and in CI (dependencies, recommends Neovim, desktop
file, icons); AUR package built from it with `makepkg`, `.SRCINFO` matches
`makepkg --printsrcinfo`; version recipes incl. pre-releases; release workflow dry
run: `.deb` and macOS universal app (x86_64 + arm64, ad-hoc signature) built.
First release v0.1.1 published by the workflow (`.deb`, macOS universal zip,
`SHA256SUMS`; checksums verified after download).
Pending: AUR account + key (package not published yet, not in the README),
install tests (Linux, macOS by a colleague).
Homebrew tap deferred (user): macOS installs from the release zip for now; the
cask template and the workflow job stay ready (skipped without the token).

- A clean machine with Neovim installed can install and run the app and connect to a
  database; without Neovim, the app explains what is missing.
- Linux: `apt install ./querymoon_X.Y.Z_amd64.deb` and `yay -S
  querymoon-bin` work; updates come with the package manager.
- macOS (tested by a colleague): the release zip, installed as in the README,
  starts on Apple Silicon and Intel (later: via `brew install --cask`).

## Needs from the user
- Later: a tap repository `bomgar/homebrew-tap` and a token (`HOMEBREW_TAP_TOKEN`
  secret) allowed to push to it (deferred).
- An AUR account with the package `querymoon-bin` and its SSH key as the
  `AUR_SSH_PRIVATE_KEY` secret.

## Decisions
- Neovim is required from the system, not bundled.
- **No Apple developer account** (user): ad-hoc signed, not notarized; brew cask
  instead of a dmg download (user's choice); tested on macOS by a colleague.
- **Linux: deb and AUR** (user's choice).
- **GitHub Actions, semantic versioning** (user's choice).
- **Updates via package manager / brew** (user's choice).
