# overlayer

A barely visible cheat sheet that floats above every window and stays out of screen sharing.
You see your talking points; your audience in Zoom, Meet or Teams does not.

Written in Rust. Runs on macOS, Windows and Linux.

## Features

- **Always on top** — above fullscreen browsers and presentations, on every desktop / Space.
- **Hidden from screen sharing**, recordings and screenshots (macOS and Windows).
- **Out of the way** — clicks pass through it, it never takes focus, and it has no Dock or taskbar icon.
- **Adapts to the background** — text turns dark on light backgrounds and light on dark ones.
- **Staggered letters** — every other letter is dimmer, so the text does not look like a solid blob on a plain background.
- **Global hotkeys** that work from any application, including vim-style keys.

## Installation

Download the archive for your system from the [Releases](../../releases) page, unpack it and run `overlayer`.

**macOS:** the binary is not signed, so remove the quarantine attribute before the first run:

```sh
xattr -d com.apple.quarantine overlayer
./overlayer
```

### Building from source

Requires [Rust](https://rustup.rs).

```sh
git clone https://github.com/morcux/overlayer.git
cd overlayer
cp notes.example.md notes.md
cargo run --release
```

On Linux you also need the usual windowing headers:

```sh
sudo apt-get install -y libxkbcommon-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libwayland-dev
```

## Usage

```sh
overlayer [path/to/notes.md] [--visible] [--foreground]
```

When started from a terminal on macOS or Linux, overlayer **detaches into the background**: you can
close the terminal and the overlay keeps running. Quit with **⌃⌥Q** / **Ctrl+Alt+Q**. Messages go to
`overlayer.log` in the system temp directory; the exact path is printed on startup.

Without a path, overlayer looks for `notes.md` in the current directory, then next to the executable.

| Flag | Effect |
|---|---|
| `--visible` | Show the overlay in screen sharing too, to check how it looks. Disables the automatic theme. |
| `--foreground` | Stay attached to the terminal and print messages there. |

### Notes file

A plain text file. Pages are separated by a line containing only `---`:

```markdown
INTRO
• Say hello
• What I am going to show

---

DEMO
• The main scenario
```

After editing the file, press **⌃⌥R** / **Ctrl+Alt+R** to reload it without restarting.

### Hotkeys

All hotkeys use **⌃⌥** on macOS and **Ctrl+Alt** on Windows and Linux.

| Key | Action |
|---|---|
| **L** / **H** or **→** / **←** | Next / previous page |
| **J** / **K** | Move the overlay down / up |
| **↑** / **↓** | Brighter / dimmer |
| **X** | Hide / show |
| **M** | Move to the next corner |
| **S** | Toggle staggered letters |
| **T** | Theme: auto / dark / light |
| **R** | Reload the notes file |
| **Q** | Quit |

## Screen capture exclusion

| System | How it works |
|---|---|
| **macOS** | `NSWindow.sharingType = .none`. The automatic theme needs *System Settings → Privacy & Security → Screen Recording* permission. |
| **Windows 10 2004+ / 11** | `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`. No permissions required. |
| **Linux** | There is no system-level way to do this, so the overlay is visible in captures. Share a single window, or keep the overlay on another monitor. The automatic theme is unavailable. |

> **Test before an important call.** Some video-call apps on recent macOS versions can capture the
> screen in a way that ignores this flag. Make a test call and look at your stream from another device.

## Configuration

Tunable constants live at the top of [`src/main.rs`](src/main.rs):

| Constant | Meaning |
|---|---|
| `WIDTH`, `HEIGHT` | Window size |
| `MARGIN` | Distance from the screen edges |
| `MOVE_STEP` | Step of the **J** / **K** move, in pixels |
| `FONT_SIZE` | Text size |
| `DEFAULT_OPACITY` | Opacity on startup |
| `OPACITY_STEP` | Step of the **↑** / **↓** brightness change |
| `ALT_LETTER` | Relative brightness of every other letter in staggered mode |

Set `OVERLAYER_DEBUG=1` to log the sampled background colour.

## License

[MIT](LICENSE)
