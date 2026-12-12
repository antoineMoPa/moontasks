# 🌚 moontasks

Agentic task board.

[![Watch the one-minute demo: create tasks, dispatch agents, review and commit](docs/assets/moontasks-demo-poster.jpg)](https://antoinemopa.github.io/moontasks/assets/moontasks-demo.mp4)

▶ [Watch the one-minute demo](https://antoinemopa.github.io/moontasks/assets/moontasks-demo.mp4)

![The moontasks board, with a task's shell open beside it](docs/assets/moontasks-workspace.png)

- Each task card owns its agents, its shells and its files.
- A card turns red when its agent waits for you or has finished.
- You review the diff in moon, send line comments back to the agent, then commit and push.
- It runs Claude, Codex, OpenCode, Pi and Minerve.
- Tasks are plain files in the repo's `.moontasks/` folder.

## Quick install

Install the latest prebuilt release:

```bash
curl -fsSL https://raw.githubusercontent.com/antoineMoPa/moontasks/main/install.sh | sh
```

This installs `moon` and the desktop launchers, and adds `~/.local/bin` to your `PATH` when
it is not on it yet.

To take both away again, run `moon uninstall` - or pick **Window › Uninstall moon** twice.
Settings, boards and each repo's `.moontasks` folder are left as they are.

Terminal only:

```bash
curl -fsSL https://raw.githubusercontent.com/antoineMoPa/moontasks/main/install.sh | sh -s mux   # moon-mux, a terminal multiplexer
```

## First run

```bash
cd your-repo
moon tasks
```

1. Click `+` under a column and type a title.
2. Click `[start]` on the card to start an agent on it.
3. When the card turns red, read what the agent did and review its changes.

## Usage

```bash
moon tasks              # the sprint board
moon review             # review local changes
moon shell              # a shell in the folder
moon edit src/main.rs   # open a file for edition
moon edit src/          # pick a file of a folder to open
```

`moon edit --wait` returns only once the file's tab is closed, so git can write its commit
messages in a moon window:

```bash
git config --global core.editor "moon edit --wait"
```

### Moontasks

The task state lives in the repo's `.moontasks/` directory.


## Build from source

Requirements:

- [Rust](https://www.rust-lang.org/tools/install)
- [Zig](https://ziglang.org/) 0.15.x, for the window's terminal
- [the silver searcher](https://github.com/ggreer/the_silver_searcher) (`ag`), which is what
  finds files by name for `⌘P` and text in them for `⌘⇧F`

```bash
./scripts/setup-dev.sh            # Rust update, Zig and submodules
export PATH="$(brew --prefix zig@0.15)/bin:$PATH"
cargo install --locked --path .   # installs moon
moon install-launchers            # optional: launchers the OS itself offers
moon review
```

`--locked` builds the dependency versions in `Cargo.lock`; without it `cargo install` re-resolves
to the newest compatible versions, which is how you end up compiling a release nobody tested.

The window embeds Ghostty's terminal emulator
([libghostty-vt](https://ghostty.org/)), which is built from Ghostty's Zig
source, so a Zig 0.15.x toolchain has to be on `PATH` at build time. On macOS:

```bash
brew install zig@0.15
export PATH="$(brew --prefix zig@0.15)/bin:$PATH"
```

Everything still links statically - the result is one executable with no runtime dependency
on Zig or on a separate server process.

## Desktop launchers

`cargo install` leaves one executable on `PATH`, which is all a shell needs. To open the
windows from the OS as well - Spotlight and Launchpad on macOS, the application menu on Linux:

```bash
moon install-launchers
```

## Crates

Three pieces of the window are libraries in their own right, kept as submodules under
`crates/` and published separately:

- [**egui_frames**](crates/egui_frames) - tabs, splits and draggable panes for egui. The
  arrangement the Moon tools workspace is made of, with nothing product-specific in it.
- [**egui_tty**](crates/egui_tty) - a terminal emulator widget for egui, on Ghostty's VT engine.
  What a shell tab holds.
- [**egui_moon_editor**](crates/egui_moon_editor) - a code editor widget for egui: a text
  buffer, a fringe of line numbers that scrolls with the code and marks the lines new since the
  last commit, a column beside it for notes about stretches of lines - the blame a file tab
  puts up - and marks drawn into the text.
  What a file tab holds.

After cloning, pull them in:

```bash
git submodule update --init --recursive
```

## Development

I usually use this as part of my debug loop:

```bash
pkill moon;  cargo install --locked --path .
```

To install launchers:

```bash
cargo install --locked --path .; moon install-launchers
```

On mac you will need to drag applications from the Applications folder to your menu bar.

## Regenerating the docs screenshots

```bash
UPDATE_SNAPSHOTS=1 cargo test --lib -- native::ui_tests::board native::ui_tests::launch
```
