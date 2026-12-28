# Contributing

This page lists what a change needs before it can be merged.

## Before you start

[ARCHITECTURE.md](ARCHITECTURE.md) describes the game: how it plays and how it
is built. If your change contradicts it or adds a layer, open an issue or a
draft pull request to discuss it before you build it. All art, names, music and
text have to be your own work or ours, as its last section says.

## Setup

- Rustup installs the toolchain pinned in `rust-toolchain.toml` on your first
  build. The minimum-Rust check also needs `rustup toolchain install 1.97.1`.
- On Linux the sound needs the ALSA headers: `libasound2-dev` on Debian and
  Ubuntu, `alsa-lib-devel` on Fedora, `alsa-lib` on Arch.
- To have markdown formatted when you commit it, run
  `git config core.hooksPath .githooks`. It uses the same biome as CI.

## Running it

```sh
cargo run --release
```

`--lag 150` plays the game as if it ran on a server with a round trip of 150
milliseconds. Every mechanic has to stay playable at that. `--data <folder>`
keeps saves, settings and the key for servers in another folder, away from your
own games.

## Checks

CI runs these commands. Run them before you ask for review:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo insta test --all-features --unreferenced reject --test-runner cargo-test
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps

cargo +1.97.1 check --all-features

cargo check --no-default-features
cargo check --no-default-features --features sim
cargo check --no-default-features --features game
cargo check --no-default-features --features audio
cargo check --no-default-features --features server
cargo check --no-default-features --features sim --target wasm32-unknown-unknown
cargo clippy --all-features --target wasm32-unknown-unknown -- -D warnings
cargo test --lib --no-default-features --features sim --target wasm32-unknown-unknown

npx -y @biomejs/biome@2.6.10 format .
typos
cargo deny check
cargo shear --deny-warnings
cargo publish --dry-run --locked
zizmor .github
```

Besides rustup, you need `cargo-insta`, `typos-cli`, `cargo-deny`,
`cargo-shear`, Node.js, [zizmor](https://docs.zizmor.sh) and the `wasm-bindgen`
CLI in the version `Cargo.lock` pins for the `wasm-bindgen` crate.

The dry run builds the crate from its package alone. Cargo can't read this
repository's SHA-256 history, so `include` in `Cargo.toml` decides what ships.

CI also runs Clippy for Windows and macOS, opens
[the browser build](#the-browser-build) and checks the crate with its direct
dependencies at their lowest allowed versions. It runs once a day as well. It
reports test coverage but doesn't fail on it. `cargo cov` prints the same
summary and needs `cargo-llvm-cov`.

The `cargo check` lines build each layer without the ones above it. The rules
(`sim`) must not depend on the screen (`game`), neither of them may depend on
the sound (`audio`) or the launcher (`app`), and the server (`server`) needs
only the rules. The last three commands of that block are for the browser.
`cargo test` plays the fixed games as wasm, and they have to come out as they do
natively.

`GAME` in `src/host/wire.rs` is the number those fixed games come to. Two
versions compare it to find out whether they play the same game. If your change
to the rules, the bots, a message or a kept game moves it, the test prints the
new number, and the next release is a new minor version.

The fixed games don't cover everything that can happen. If you change how
something plays and `GAME` stays the same, add 1 to `FORMAT` in
`src/host/log.rs`, which is part of it.

A change in behaviour needs a test that fails without it.

## Balance

Changing the bots or a number in `assets/rules.ron` can upset the balance. This
command plays 2,000 games of bots and prints each measure beside its target. It
exits with 1 when a target is missed. CI does not run it.

```sh
cargo run --release --features balance --bin balance
```

`--games <n>` sets how many games it plays and `--seed <n>` which ones.
`--mode <name>` and `--world <name>` keep it to one mode or one world, such as
`--mode quick`.

## The browser build

The same binary builds as wasm and runs as a static page.

```sh
.github/scripts/page.sh
python -m http.server -d _site
```

Then open <http://localhost:8000>. Adding `?lag=150` to the address does what
`--lag 150` does in a terminal. `BROWSER=chromium .github/scripts/page-smoke.sh`
opens the page in a browser without a window and says whether the game draws. CI
builds the page and opens it on every pull request.

## The server

`sapiend` runs games over SSH for people on different machines. It needs a Unix
system. Players need `ssh` on their own machine and a version that plays the
same game as the server's. All versions with the same minor version do.

```sh
cargo run --release --features server --bin sapiend -- --data /tmp/sapiend
cargo run --release -- --on localhost
```

Run the second line in a terminal of its own. It makes a game on the server and
shows its code. The next player joins with
`--on localhost --join <code> --data /tmp/second`. Every player needs a data
folder of their own, which `--data` names, because the key in it says who they
are.

To install it from a release, on a machine with systemd:

```sh
wget https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapiend-x86_64-unknown-linux-gnu.tar.gz
tar xzf sapiend-x86_64-unknown-linux-gnu.tar.gz
cd sapiend-x86_64-unknown-linux-gnu
sudo install sapiend /usr/local/bin/
sudo cp sapiend.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now sapiend
```

Or build it with
`cargo build --release --locked --no-default-features --features server --bin sapiend`
and take the service file from `server/`.

The server listens on port 2222, so the firewall has to let that through.
Anybody who can reach the port can play. The server counts people by their
address, so don't put a proxy in front of it that hides addresses.

`/var/lib/sapiend` has these files and folders:

- `key`, by which players recognise the server.
- `games`, the finished games. They take 1 GB at most, and the oldest are
  deleted first.
- `visits`, a file for each day, in UTC, that says who came. It is deleted after
  14 days. The game tells players so, so don't keep copies for longer.
- `bans`, which you write yourself if there is somebody to keep out.

A line of `visits` has the time, the game's code, what became of the player,
their key and their network. People who play with strangers never see a code, so
in their case go by the time and the suit. Say a player tells you that whoever
has the red suit spoils the game `BKQT`:

```sh
sudo grep -hr 'BKQT red' /var/lib/sapiend/visits
# 10:55:40 BKQT red          SHA256:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE 192.0.2.7
echo 'SHA256:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE incites everybody' |
  sudo tee -a /var/lib/sapiend/bans
```

A line of `bans` starts with a key, an address such as `192.0.2.7`, or a network
such as `192.0.2.0/24` or `2001:db8:1::/48`. After that you can write what you
like, and a line that starts with `#` is a comment. The server picks up a change
within 5 seconds and applies it to people in the middle of a game too. Its log
says how many bans there are and which lines make no sense.

A new key costs nothing, so if somebody comes back, ban their network too.

To update the server, install the new version and run
`sudo systemctl restart --no-block sapiend`. The old one then takes no new games
and ends with the last of the running ones. systemd gives it two hours for that.
After that the new one starts. To end the running games at once, use
`sudo systemctl kill -s INT sapiend`.

`journalctl -u sapiend` shows which games began and ended. To see how one went:

```sh
sudo sapiend replay /var/lib/sapiend/games/<file>
```

A file's name has the time the game ended, in seconds since 1970, its code and
the version that played it. If your version plays differently, the replay comes
to another game or can't read the file, and says so.

## Commits and pull requests

Open one pull request per change. Pull requests are squash-merged, so the title
and description become the commit message on `main`.

Write the title as a
[conventional commit](https://www.conventionalcommits.org/):
`<type>(<scope>): <subject>`, where the type is one of `feat`, `fix`, `docs`,
`style`, `refactor`, `perf`, `test`, `chore`, `build` or `ci`.

If users will notice the change, add an entry to [CHANGELOG.md](CHANGELOG.md)
under `[Unreleased]`, in
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) form, saying what the
software now does differently. If your change alters an entry that hasn't been
released yet, edit that entry instead of adding one.

The maintainer merges a pull request once the checks pass and every review
conversation is resolved.

## License

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as in the [README](README.md#license), without any additional
terms or conditions.
