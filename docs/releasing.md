# Releasing

Versions follow [semantic versioning](https://semver.org/). One version is shared
by the Cargo workspace, `package.json` and the app bundle (Tauri reads it from
Cargo).

1. `just set-version X.Y.Z` (also updates `Cargo.lock`; `just version-check` runs in
   `just check` and CI).
2. Commit, push, wait for CI.
3. `git tag vX.Y.Z && git push origin vX.Y.Z`.

The [Release workflow](../.github/workflows/release.yml) then:

- checks the tag matches the version,
- checks that the [CI workflow](../.github/workflows/ci.yml) succeeded for the
  tagged commit (it waits while a CI run is still in progress and fails otherwise,
  so nothing is published from an untested commit),
- builds the `.deb` (Ubuntu 22.04, for older glibc) and the macOS universal app
  (ad-hoc signed, not notarized),
- publishes a GitHub Release with the files and `SHA256SUMS` (tags with a `-`, e.g.
  `v1.0.0-rc.1`, become pre-releases),
- for tags without a `-` only (pre-releases stay off the package managers):
  - updates the Homebrew cask in `bomgar/homebrew-tap` if the `HOMEBREW_TAP_TOKEN`
    secret is set (a token allowed to push to that repository; not set up yet, so
    this step is skipped),
  - updates the AUR package `querymoon-bin` if the `AUR_SSH_PRIVATE_KEY` secret
    is set (the private key of an SSH key registered with the AUR account). The
    AUR host key is pinned in the workflow; if the AUR ever rotates it, compare
    the new key's fingerprint with the one on https://aur.archlinux.org/ and
    update the workflow.

Starting the workflow by hand (Actions → Release → Run workflow) is a dry run: it
builds the packages and keeps them as workflow artifacts, but publishes nothing.

Actions in the workflows and in `.github/actions/setup` are pinned to commit SHAs
with a `# vX.Y.Z` comment; Dependabot opens weekly pull requests to bump them.

Package templates live in [`packaging/`](../packaging); `packaging/render.sh
VERSION DEB_SHA256 MACOS_SHA256 OUT_DIR` renders them (the workflow does this).
Locally: `just bundle-deb`, `just bundle-macos` (on a Mac with both Rust targets).
