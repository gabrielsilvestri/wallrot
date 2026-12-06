# wallrot: a different wallpaper on each monitor, for Windows

**wallrot is a free, open-source wallpaper manager for Windows 11 that sets a different wallpaper on each monitor, matches portrait and landscape screens, rotates only the images you pick, and plays animated video wallpapers through Lively.** It is a single 1.2 MB Rust executable with no background process for static wallpapers: a scheduled task runs it, it changes the wallpapers in milliseconds, and it exits.

[Português (Brasil)](README.pt-BR.md) · [Download](https://github.com/gabrielsilvestri/wallrot/releases/latest) · [How it compares to Wallpaper Engine](#wallrot-vs-wallpaper-engine-lively-and-the-windows-slideshow) · [FAQ](#faq)

![wallrot window: three monitors (portrait, landscape, portrait) with a preset, a rotation badge on each monitor and the image gallery below](docs/janela.png)

## Features

- **Per-monitor wallpapers.** Each monitor gets its own image, its own rotation or its own video. Mixed setups work: a 2560×1440 landscape monitor between two 1080×1920 portrait monitors is the setup it was built on.
- **Portrait and landscape matching.** The gallery only offers images that fit the selected monitor (same orientation and at least half its resolution), so a vertical monitor never gets a stretched landscape picture.
- **Rotations you build yourself.** Mark the images for a monitor, or use a whole folder. Nothing rotates unless you set it up. Every rotation goes through all its images before repeating, and the image on screen is never picked twice in a row.
- **Presets.** Save the whole multi-monitor setup ("Work", "Night", "Focus") and switch with one click.
- **Animated and video wallpapers.** MP4 and WebM files play on any monitor through [Lively Wallpaper](https://github.com/rocksdanister/lively). wallrot opens Lively only while the active preset has a video and closes it when it doesn't.
- **Built-in search and download.** Anime and illustration art from Danbooru, yande.re and Gelbooru by tag, animation clips from Sakugabooru, and live wallpapers from MoeWalls, WallpaperWaifu, MotionBGs and DesktopHut in one search, filtered to vertical videos when the monitor is in portrait.
- **Undo for every change**, keyboard shortcuts (1, 2, 3 pick a monitor; Esc cancels) and a window that closes itself when you close it.

![Building a rotation for a portrait monitor: marked images, a counter and the Save rotation button](docs/rodizio.png)

## Install

Requirements: Windows 11 64-bit (Windows 10 should work but is untested), Google Chrome or Microsoft Edge for the window. Lively Wallpaper only if you want video wallpapers.

1. Download `wallrot-windows-x64.zip` from the [latest release](https://github.com/gabrielsilvestri/wallrot/releases/latest) and unzip it to a folder that will stay put, like `C:\Tools\wallrot`. The program keeps its settings in that folder.
2. In that folder, run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File install.ps1             # rotation every 12 hours
   powershell -ExecutionPolicy Bypass -File install.ps1 -Hours 6    # or another interval
   powershell -ExecutionPolicy Bypass -File install.ps1 -WithLively # also install Lively for videos
   ```

3. Open **wallrot** from the Start menu.

The first run adds your `Pictures` folder to the library. Add more folders with **+ Pasta** in the window. `uninstall.ps1` removes the tasks and the shortcut and leaves your images alone.

The executable is not code-signed, so Windows SmartScreen may warn on first launch. You can build it yourself from source (below) instead.

### Build from source

```powershell
git clone https://github.com/gabrielsilvestri/wallrot
cd wallrot
powershell -File build.ps1   # cargo build --release, then copies wallrot.exe next to the scripts
```

Needs Rust 1.85 or newer (edition 2024) with the MSVC toolchain.

## wallrot vs Wallpaper Engine, Lively and the Windows slideshow

| | wallrot | Wallpaper Engine | Lively Wallpaper | Windows slideshow |
|---|---|---|---|---|
| Price | Free | Paid, on Steam | Free | Built in |
| Open source | Yes (MIT) | No | Yes (GPLv3) | No |
| Different wallpaper per monitor | Yes | Yes | Yes | Yes (single pictures) |
| A different rotation folder per monitor | Yes | | | No, one folder for all monitors |
| Picks images by monitor orientation | Yes | | | No |
| Video wallpapers | Yes, through Lively | Yes | Yes | No |
| Process running for static wallpapers | None | The app stays open | The app stays open | None |

Blank cells are features this project has not verified in that program.

**When to pick which.** Wallpaper Engine has the largest library (the Steam Workshop) and interactive, scene and web wallpapers; wallrot does not try to replace that. wallrot is for people who mostly use still images, run several monitors with different shapes, and want per-monitor rotations and presets without a program sitting in memory. Lively is an excellent free player for video and web wallpapers, and wallrot uses it as its video engine instead of reinventing one.

## How it works

- **Wallpapers:** the Windows `IDesktopWallpaper` COM API sets an image per monitor. Windows itself keeps showing it, so nothing needs to stay running.
- **Rotation:** a Task Scheduler task runs `wallrot.exe` every N hours. It changes the monitors that have a rotation and exits. A second task at logon brings video wallpapers back and exits right away when the active preset has none.
- **Window:** `wallrot.exe ui` starts a small HTTP server on `127.0.0.1` and opens it as a Chrome or Edge app window. The server stops by itself about two minutes after the window closes.
- **Video:** wallrot sends `setwp` and `closewp` commands to Lively and closes Lively when no monitor in the active preset plays a video. Every command has a time limit, so a stuck Lively never freezes the window.
- **Files:** `pastas.txt` lists your image folders (subfolders included), `presets.json` holds the presets. Thumbnails and rotation history live in `%LOCALAPPDATA%\wallrot`.

### Resource use

Measured on Windows 11 with an RTX 4070 SUPER:

- Static images: no resident process. The scheduled run takes milliseconds.
- One 1080p video wallpaper (Lively with mpv, hardware decoding): about 416 MB of RAM and 0.4% CPU.
- Three video wallpapers: about 812 MB of RAM and 1% CPU.

## FAQ

### How do I set a different wallpaper on each monitor in Windows 11?
Windows lets you right-click a picture in Settings > Personalization > Background and pick a monitor, but its slideshow uses one folder for every monitor. wallrot gives each monitor its own image, rotation or video, and saves the whole setup as a preset.

### Is wallrot a free alternative to Wallpaper Engine?
For still images and video wallpapers on multiple monitors, yes: it is free and MIT licensed. It does not run Wallpaper Engine scenes, web wallpapers or Steam Workshop items.

### Does it work with vertical (portrait) monitors?
Yes. It reads each monitor's orientation and resolution and only offers images that fit. The video search asks DesktopHut for vertical videos when the selected monitor is in portrait.

### Will it slow down my PC or games?
With still images nothing stays in memory between rotations. Video wallpapers cost what Lively costs (numbers above), and only while a preset with video is active.

### Can I use live or animated wallpapers?
Yes, MP4 and WebM, from your folders or downloaded in the window. Install Lively Wallpaper (`winget install rocksdanister.LivelyWallpaper` or `install.ps1 -WithLively`). wallrot starts and stops Lively by itself, so you can turn off Lively's "start with Windows" option.

### Can I change how often it rotates?
Yes: `install.ps1 -Hours N`, or change the interval of the `wallrot` task in Task Scheduler. "Próxima" in the window and "Trocar agora" rotate immediately.

### Is the interface in English?
Not yet. The window is in Brazilian Portuguese. The words you need: *Presets*, *Montar rodízio* (build rotation), *Salvar rodízio* (save rotation), *Próxima* (next), *Trocar agora* (rotate now), *Minhas imagens* (my images), *Meus vídeos* (my videos), *Desfazer* (undo). An English translation is a welcome contribution.

### Where do downloaded images and videos go?
Into a `Baixados` (images) or `Animados` (videos) subfolder of your main library folder (the one named `Wallpapers`, or else the first one in `pastas.txt`), so they show up in the gallery and can join rotations.

## Notes

- Downloads come from third-party sites. The art belongs to its artists; use it for personal wallpapers and respect each site's terms.
- Gelbooru support is new and untested against the live site. If Gelbooru asks for an API key, copy the `&api_key=...&user_id=...` line from your Gelbooru account settings into a `gelbooru.txt` file next to `wallrot.exe`.
- Sakugabooru search needs the full tag, like `sousou_no_frieren`; most clips are around 480p.
- Lively Wallpaper is a separate GPLv3 program that wallrot calls from the command line; it is not bundled.
- Fonts bundled in the window: Hanken Grotesk and JetBrains Mono, both under the SIL Open Font License (`ui/fonts`).

## License

[MIT](LICENSE)
