# cozy-lofi-3D

**A cozy little 3D room that floats on your Linux desktop, with a tiny companion living in it.**

They read, type, snack and nap on their own while the light outside the window follows your clock. Move the furniture, repaint the walls, put on some lo-fi, and leave it in the corner of your screen while you work.

| Choose a companion | Claude's Room at dusk |
|:---:|:---:|
| <img src="docs/en/pick.webp" width="400" alt="Picker screen with two characters, Claude and Deepseek"> | <img src="docs/en/claude.webp" width="400" alt="Claude typing on a laptop in a room full of books"> |
| **Deepseek's Room by day** | **Deepseek's Room at night** |
| <img src="docs/en/fish.webp" width="400" alt="Deepseek eating rice at a low heated table in a blue room"> | <img src="docs/en/fish-night.webp" width="400" alt="Deepseek asleep in bed under fairy lights"> |

## Features

- **Two companions, two rooms.** Claude lives among bookshelves. Deepseek lives between the bed and the rice cooker.
- **They do their own thing.** They wander between the furniture, sit, read, write, eat and doze off, and their eyes follow your cursor.
- **Real time of day.** Daylight, lamps, the view from the window and the clock on the wall match your local time.
- **Room editor.** 70 pieces of furniture and decor to place, turn, swap and recolor.
- **Four built-in tracks.** All synthesized on the fly, with no audio files.
- **Small footprint.** See [Performance](#performance).

## Make it your own

Press `E` to open the editor. Click a piece to add it or drag it into the room, then save the result to **My Rooms**.

<img src="docs/en/edit.webp" width="820" alt="Room editor with a catalog of furniture on the right">

Every piece has its own paintable parts, and so do the walls, floor and curtains.

| Recolor anything | A room built from the catalog |
|:---:|:---:|
| <img src="docs/en/colors.webp" width="480" alt="Color panel with a palette and sliders"> | <img src="docs/en/custom.webp" width="350" alt="A pink striped room with Deepseek asleep on the sofa"> |

Your companion adapts to the new layout: they walk around what you placed and sit on the sofas, beds and chairs they can reach. The two original rooms are never overwritten.

## Download

Get the prebuilt x86_64 binary from [Releases](https://github.com/gloomydog/cozy-lofi-3D/releases). It was built on Arch Linux and needs glibc 2.43 or newer. On older distributions, build from source instead.

```sh
tar xf cozy-lofi-3D-v0.1.0-x86_64-linux.tar.gz
./cozy-lofi-3D-v0.1.0/cozy-room
```

It runs on a Wayland session only. It was developed on KDE Plasma 6, other compositors are untested, and X11 is not supported.

## Build from source

You need:

- Linux with a Wayland session
- A recent stable Rust toolchain with edition 2024 support
- The EGL, Wayland, xkbcommon and ALSA libraries (`libEGL`, `libwayland-client`, `libwayland-egl`, `libxkbcommon`, `libasound`)

```sh
git clone https://github.com/gloomydog/cozy-lofi-3D.git
cd cozy-lofi-3D
cargo build --release
./target/release/cozy-room
```

| Option | Meaning |
|---|---|
| `--char claude` / `--char deepseek` | Skip the picker |
| `--size HEIGHT` | Window height in pixels (default 720) |
| `--hour 0-24` | Fix the time of day (default: now) |
| `--music`, `--track 1-4`, `--volume 0-1` | Start with music, choose the track, set the volume |
| `--edit` | With `--char`, start in the editor |

## Controls

| Input | Action |
|---|---|
| Left click | Say hi, or send your companion to that spot |
| Left drag / right drag | Turn the room / move the window |
| Wheel | Resize |
| `E` / `R` | Edit the room / open My Rooms |
| `C` | Change companion |
| `M` / `N` | Music on or off / next track |
| `T` | Cycle the time: now, day, evening, night |
| `Space` | Do something else |
| `Esc`, `Q`, middle click | Quit |

**In the editor**

| Input | Action |
|---|---|
| Drag furniture | Move it, along with anything standing on it |
| Wheel or `R` / arrow keys | Turn / nudge |
| `D` / `Delete` | Copy / remove |
| `Z` / `Y` | Undo / redo |
| `S` / `Esc` | Save to My Rooms / done |

**Tracks:** Lofi Beats, Rainy Night, Morning Piano, Sleepy Ambient.

Rooms are saved in `~/.local/share/cozy-room/my-rooms.json`.

## Performance

Measured at 720 px on one machine with an AMD GPU:

| | CPU (one core) | Memory (PSS) |
|---|---|---|
| Normal | 3–4% | 31–36 MB |
| With music | 9–10% | 33–37 MB |
| While editing | about 12% | about 54 MB |

GPU memory is not included. Light and shadow are baked into vertex colors only when the layout changes, which takes about 3 seconds in the background, so ordinary frames need no shadow pass. Drawing drops to 20 fps when little is moving and pauses while the window is hidden.

## Credits: character models

**The character models are not original to this project. They are reused from these repositories:**

| Character | Source | License |
|---|---|---|
| Claude | [gloomydog/claude-chan-3D](https://github.com/gloomydog/claude-chan-3D) | [MIT](assets/claude-LICENSE) |
| Deepseek | [gloomydog/big-fat-fish-3D](https://github.com/gloomydog/big-fat-fish-3D) | [MIT](assets/fish-LICENSE) |

The copies in `assets/` are reduced versions of those models, and extra poses such as sitting back and reaching for the desk are applied by the app. The model loading, hair physics and character rendering code is adapted from claude-chan-3D. The rooms, furniture and music were made for this project.

This is an unofficial fan project. It is not affiliated with or endorsed by Anthropic or DeepSeek.

## License

[MIT](LICENSE)
