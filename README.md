# cozy-lofi-3D

**English** | [简体中文](README.zh-CN.md)

**A cozy little 3D room that floats on your Linux or Windows desktop, with a tiny companion living in it.**

**[Get it on itch.io](https://gloomydog-game.itch.io/claude-chan-big-fat-fish-lofi-cozy-room)** or from [GitHub Releases](https://github.com/gloomydog/cozy-lofi-3D/releases).

They read, type, snack and nap on their own while the light outside the window follows your clock. Move the furniture, repaint the walls, put on some lo-fi, and leave it in the corner of your screen while you work.

| Choose a companion | Claude's Room at dusk |
|:---:|:---:|
| <img src="docs/en/pick.webp" width="400" alt="Picker screen with two characters, Claude and Deepseek"> | <img src="docs/en/claude.webp" width="400" alt="Claude typing on a laptop in a room full of books"> |
| **Deepseek's Room by day** | **Deepseek's Room at night** |
| <img src="docs/en/fish.webp" width="400" alt="Deepseek eating rice at a low heated table in a blue room"> | <img src="docs/en/fish-night.webp" width="400" alt="Deepseek asleep in bed under fairy lights"> |
| **Washitsu** | **Manor Tea Room** |
| <img src="docs/washitsu.webp" width="400" alt="Japanese room with tatami, shoji and a tokonoma alcove"> | <img src="docs/manor.webp" width="400" alt="English manor room with a fireplace and a tea set"> |

## Features

- **Two companions, two rooms.** Claude lives among bookshelves. Deepseek lives between the bed and the rice cooker.
- **Two themed rooms.** A Japanese washitsu and an English manor tea room, ready in My Rooms for either companion. Their wall and floor styles work in any room, from the **Colors** tab.
- **They do their own thing.** They wander between the furniture, sit, read, write, sip tea, eat and doze off, and their eyes follow your cursor. Put some music on and they may dance.
- **Real time of day.** Daylight, lamps, the view from the window and the clock on the wall match your local time.
- **Room editor.** 155 pieces of furniture, decor and PC gear to place, turn, swap and recolor.
- **Windows and room size.** Eleven kinds of windows to move, resize and repaint, in a room that grows up to four times the floor area.
- **Seven built-in tracks.** All synthesized on the fly, with no audio files.
- **Small footprint.** See [Performance](#performance).

## Make it your own

Press `E` to open the editor. Click a piece to add it or drag it into the room, then save the result to **My Rooms**.

<img src="docs/en/edit.webp" width="820" alt="Room editor with a catalog of furniture on the right">

Every piece has its own paintable parts, and so do the walls, floor and curtains.

Windows are pieces too: drag them along either wall, and the opening and the sunlight follow. The **Size** tab changes the selected window, or the room itself from 3.4 m to 6.8 m a side.

<img src="docs/wide.webp" width="820" alt="A room at four times the original area with several kinds of windows">

| Recolor anything | A room built from the catalog |
|:---:|:---:|
| <img src="docs/en/colors.webp" width="480" alt="Color panel with a palette and sliders"> | <img src="docs/en/custom.webp" width="350" alt="A pink striped room with Deepseek asleep on the sofa"> |

Your companion adapts to the new layout: they walk around what you placed and sit on the sofas, beds and chairs they can reach. The built-in rooms are never overwritten.

## Download

Get the prebuilt x86_64 files from [Releases](https://github.com/gloomydog/cozy-lofi-3D/releases).

| System | File | Install |
|---|---|---|
| Debian 12 or newer, Ubuntu 22.04 or newer | `cozy-room_0.2.0_amd64.deb` | `sudo apt install ./cozy-room_0.2.0_amd64.deb` |
| Arch Linux | `cozy-room-0.2.0-1-x86_64.pkg.tar.zst` | `sudo pacman -U cozy-room-0.2.0-1-x86_64.pkg.tar.zst` |
| Other Linux (glibc 2.34 or newer) | `cozy-lofi-3D-v0.2.0-x86_64-linux.tar.gz` | Unpack and run `cozy-room` |
| Windows 10 or newer | `cozy-lofi-3D-v0.2.0-x86_64-windows.zip` | Unzip and open `cozy-room.exe` |

**Linux.** After installing a package, start **Cozy Room** from the app menu or run `cozy-room`. It needs a Wayland session; X11 is not supported. It was developed on KDE Plasma 6, and other compositors are untested.

**Windows.** It needs 64-bit Windows and a graphics driver with OpenGL 3.3. The program is not code-signed, so SmartScreen may warn you the first time. So far it has only been tested under Wine, not on a real Windows PC.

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

`tools/build_linux.sh` makes the Linux packages (needs Podman), and `tools/build_windows.sh` cross-compiles the Windows version from Linux. Both write to `target/dist`.

| Option | Meaning |
|---|---|
| `--char claude` / `--char deepseek` | Skip the picker |
| `--size HEIGHT` | Window height in pixels (default 720) |
| `--hour 0-24` | Fix the time of day (default: now) |
| `--music`, `--track 1-7`, `--volume 0-1` | Start with music, choose the track, set the volume |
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
| Wheel with a window selected | Resize the window |
| `D` / `Delete` | Copy / remove |
| `Z` / `Y` | Undo / redo |
| `S` / `Esc` | Save to My Rooms / done |

**Tracks:** Lofi Beats, Rainy Night, Morning Piano, Sleepy Ambient, Tatami Breeze, Afternoon Tea, Corner Cafe.

Rooms are saved in `~/.local/share/cozy-room/my-rooms.json`, or `%APPDATA%\cozy-room\my-rooms.json` on Windows.

## Performance

Measured on Linux at 720 px on one machine with an AMD GPU:

| | CPU (one core) | Memory (PSS) |
|---|---|---|
| Normal | about 4% | about 30 MB |
| With music | about 9% | about 33 MB |
| Editor open | about 5% | about 44 MB |
| Largest room | about 5% | about 30 MB |
| Editor open, largest room | about 5% | about 48 MB |

GPU memory is not included. Baking light after you move furniture briefly uses more. The Windows version has not been measured and is heavier, because each frame is copied back from the GPU. Light and shadow are baked into vertex colors only when the layout changes, which takes about 3 seconds in the background (about 6 for the largest room), so ordinary frames need no shadow pass. Drawing drops to 20 fps when little is moving and pauses while the window is hidden.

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
