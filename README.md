# S.A.P.I.E.N.

[![Crate Badge]][Crate] [![CI Badge]][CI] [![License Badge]][License]

**Semi-Autonomous Primate for Industry, Extraction and Nepeta.** A four-seat
trading game for the terminal and the browser, heavily inspired by the 1980s C64
game M.U.L.E.

![Cats claim plots in a land rush, buy a human and put it to work, and haggle in an auction][Demo]

**[Play it in the browser](https://slightlyfunnydeal.github.io/sapien/)**, alone
against three bots, or [install it](#install) for the terminal, where up to four
people can play together.

## Requirements

- To play in the browser, a keyboard and WebGL2.
- To install it, Linux (Ubuntu 22.04, Debian 12 or a current Fedora, or newer),
  Windows, or macOS 11 or newer.
- A terminal with truecolor and at least 144 × 42 cells: make the window large
  or the text small. Best on terminals that support key release, such as kitty,
  Ghostty, foot, WezTerm or Alacritty.

## Install

- **Homebrew** (macOS):

  ```sh
  brew install SlightlyFunnyDeal/tap/sapien
  ```

- **Scoop** (Windows):

  ```sh
  scoop bucket add slightlyfunnydeal https://github.com/SlightlyFunnyDeal/scoop-bucket
  scoop install sapien
  ```

- **Debian, Ubuntu, Fedora** and others: a `.deb` or `.rpm`, for x86_64 or
  aarch64, from the [releases page][Releases]. On Debian and Ubuntu:

  ```sh
  wget https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapien-x86_64-unknown-linux-gnu.deb
  sudo apt install ./sapien-x86_64-unknown-linux-gnu.deb
  ```

  On Fedora:

  ```sh
  sudo dnf install https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapien-x86_64-unknown-linux-gnu.rpm
  ```

- **cargo-binstall** (Linux and Windows), which fetches the released program:

  ```sh
  cargo binstall sapien
  ```

- **Cargo**, which builds it from source. On Linux this needs
  [ALSA's headers][Setup]:

  ```sh
  cargo install --locked sapien
  ```

Or download a prebuilt archive from the [releases page][Releases]:

- Linux, x86_64 or aarch64, as a tarball:

  ```sh
  curl -LO https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapien-x86_64-unknown-linux-gnu.tar.gz
  tar xzf sapien-x86_64-unknown-linux-gnu.tar.gz
  ```

- macOS, Apple silicon or Intel. It is not signed, and macOS blocks it if you
  download it in a browser, so use `curl`:

  ```sh
  curl -LO https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapien-universal-apple-darwin.zip
  unzip sapien-universal-apple-darwin.zip
  ```

- Windows, x86_64, as [sapien-x86_64-pc-windows-msvc.zip][Windows]: unzip it and
  start `sapien.exe` in Windows Terminal. It is not signed, so Windows warns the
  first time; choose "More info", then "Run anyway".

On an ARM computer running Linux, use `aarch64` in place of `x86_64` in these
names. The game does not update itself. Run `brew upgrade` or
`scoop update sapien`, or install the new version the way you installed the old
one.

## Playing

Run `sapien` to start. The arrow keys and Space or Enter work the menus. In a
game you walk with the arrow keys or WASD, and Space does what the line at the
bottom of the screen asks for. On a plot, `o` makes its human work late and `i`
inspects them. `f` speeds up the bots' turns, `m` turns off the music and then
all sound, and `?` opens the manual. Esc pauses the game and lets you leave it.
You can continue it later from the title screen.

Games, your settings and what you type under Online are saved in your data
folder: `~/.local/share/sapien` on Linux, `~/Library/Application Support/sapien`
on macOS and `%APPDATA%\sapien` on Windows. `--data <folder>` uses another
folder, and whoever plays from it counts as a different player. The browser
version keeps its own game and settings, also on your machine.

### With other people

You can [run a server][Server] on Linux or macOS. Everybody needs `ssh` and the
same minor version of the game as the server: 0.1.1 plays with 0.1.0, but 0.2.0
does not.

Choose Online on the title screen and type the server's name or address. Create
makes a game and shows its code. Anyone with the code can join, and can come
back with it later. You choose your cat while you wait, and whoever came first
starts the game. Bots fill the empty seats, and play yours while you are gone.

The keys `1` to `6` each say a set phrase to the others. After the last round,
Space takes you to another game with the same code. Play strangers puts you in a
game with whoever else wants one on that server, and it begins within 45
seconds.

`--on <host>` skips the title screen and makes a game. Add `--join <code>` to
join one instead.

A server writes down the key and address of everyone who comes to play, and
deletes them after two weeks. The game makes this key for itself and keeps it in
your data folder.

## Status

S.A.P.I.E.N. follows Semantic Versioning. [CHANGELOG.md][Changelog] lists what
changed in each version. [ARCHITECTURE.md][Architecture] has the rules in full,
numbers included, and describes how the game is built.

## Contributing

Bug reports and changes are welcome. [CONTRIBUTING.md][Contributing] lists the
setup and the checks to run before opening a pull request.

## License

Code, art, music and text are licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE][Apache])
- MIT license ([LICENSE-MIT][MIT])

at your option. The page's font, Unscii, is in the public domain.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

[Crate]: https://crates.io/crates/sapien
[Crate Badge]:
  https://img.shields.io/crates/v/sapien?logo=rust&style=flat-square&color=E05D44
[CI]: https://github.com/SlightlyFunnyDeal/sapien/actions/workflows/ci.yml
[CI Badge]:
  https://img.shields.io/github/actions/workflow/status/SlightlyFunnyDeal/sapien/ci.yml?style=flat-square&logo=github
[License]: #license
[License Badge]:
  https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square
[Demo]:
  https://raw.githubusercontent.com/SlightlyFunnyDeal/sapien/HEAD/assets/demo.gif
[Releases]: https://github.com/SlightlyFunnyDeal/sapien/releases/latest
[Setup]:
  https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/CONTRIBUTING.md#setup
[Windows]:
  https://github.com/SlightlyFunnyDeal/sapien/releases/latest/download/sapien-x86_64-pc-windows-msvc.zip
[Server]:
  https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/CONTRIBUTING.md#the-server
[Changelog]: https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/CHANGELOG.md
[Architecture]:
  https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/ARCHITECTURE.md
[Contributing]:
  https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/CONTRIBUTING.md
[Apache]: https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/LICENSE-APACHE
[MIT]: https://github.com/SlightlyFunnyDeal/sapien/blob/HEAD/LICENSE-MIT
