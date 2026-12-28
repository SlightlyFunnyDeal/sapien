# Releasing

The release workflow publishes the crate to crates.io. It attaches the programs
for Linux, Windows and macOS and the `.deb` and `.rpm` packages to a GitHub
Release, and puts the browser version on GitHub Pages. The Homebrew tap and the
Scoop bucket follow it.

All patch versions of a minor version play together, on a server too, and go on
with each other's games. If the rules or the bots play differently than in the
last release, or the messages to and from a server are different, `GAME` in
`src/host/wire.rs` has changed and the release has to be a new minor version.

Such a version needs its own server and drops the game that waits on a player's
title screen. Its changelog has to say so.

1. **Release branch.** On `chore/release-x.y.z`, rename `## [Unreleased]` in
   `CHANGELOG.md` to `## [x.y.z] - YYYY-MM-DD`, and open a new empty
   `## [Unreleased]` above it. The renamed section needs a note, or the release
   is refused.

   Set the `version` in `Cargo.toml`, then run `cargo check` so that
   `Cargo.lock` records it, because the release build is `--locked`. If the
   rules or the bots changed, run [the balance](CONTRIBUTING.md#balance), which
   CI does not. Open a pull request.

2. **Rehearse the release.** Once the pull request's CI is green, run
   `.github/workflows/release.yml` by hand from its branch. It builds and
   packages every target and installs the `.deb` and `.rpm` (on ARM only the
   `.deb`). It starts the game from those and from the zips, and opens the page.
   Without a tag it publishes nothing.

   CI only lints for Windows and macOS, so this is where you find out that a
   build fails there. Fix it on the branch and run the workflow again.

   Then merge, but only onto a `main` that has not moved since the branch left
   it, so that you tag what you rehearsed. Nothing after this step can be taken
   back.

3. **Tag the merge commit and push the tag:**

   ```sh
   git tag -s vx.y.z -m vx.y.z
   git push origin vx.y.z
   ```

   The tag runs `.github/workflows/release.yml` again. It goes on only if:
   - the tag is `v` and the crate's version, is signed by the maintainer, and
     points at a commit on `main`
   - the changelog has notes for the version
   - a patch version plays with the one before it
   - no dependency has been yanked or has a RustSec advisory that `deny.toml`
     does not ignore

   It then builds and starts everything, as in the rehearsal. After that it
   publishes the crate with a short-lived token that only the `crates-io`
   environment gets, attests each file, creates the GitHub Release with the
   changelog's section as its notes, and deploys the page.

   If pushing the tag started no run, run the workflow by hand from the tag
   ("Use workflow from" the tag). If a run fails, rerun only its failed jobs.

4. **The package repos.** The tap and the bucket check for a release on a
   schedule and update themselves within hours. A day later, check that
   `SlightlyFunnyDeal/homebrew-tap` and `SlightlyFunnyDeal/scoop-bucket` each
   have a commit for `x.y.z`. GitHub switches off a scheduled workflow after 60
   days without activity. If one of them has no commit, enable its workflow on
   its Actions page and run it there.
