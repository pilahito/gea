# Gea

[Español (README.es.md)](README.es.md)

Visual and reversible Linux desktop and dotfiles manager written in Rust + GTK4.

<!-- Replace with a real screenshot or GIF before announcing v1.0.0 -->
![Gea screenshot](assets/screenshot.png)

## What Gea Does

- **Multi-compositor & multi-source catalog:** Curated shells (`assets/catalogo.json`, offline-ready with refreshable cache and verified open-source Fonts, Widgets, Cursors, Icons, Themes, Docks, Wallpapers, and Local AI catalogs) plus public discovery across GitHub, GitLab, Codeberg, AUR, GNOME Extensions, KDE Store, Pling, Flathub, Lemmy, and an **incremental `r/unixporn` scanner** with persistent history, deduplication, `429`/`Retry-After` backoff, favorites, and palette extraction.
- **Supports modern Linux desktops:** Hyprland (`.conf` and `.lua`), Umbriel + Mandara (with Monstar, Dux Files, and Helix detection), Sway, Niri, KDE Plasma, Xfce, LXQt, labwc, Wayfire, and more.
- **Dedicated Wallpapers section (8 tabs):** Standalone **Wallpapers** section featuring **Library** (search, favorites, subfolder/collection filters, custom folders), **Animated** (`mpvpaper` GPU video/GIF playback with game auto-pause), **Images** (`awww`/`swww` with configurable transitions & palette extraction), **Slideshow**, **Effects** (monitor, video fit, brightness/contrast/saturation, FPS), **Steam Workshop** (`431960` via `linux-wallpaperengine`), **Online** (SFW Wallhaven search with cached thumbnails), and **Create** (pure-Rust local PNG generator in `1920×1080` or `2560×1440` with 4 styles and current Gea palette sync).
- **Isolated live preview:** "See it live" boots the whole project in a nested Hyprland window (needs `bubblewrap`): throw-away home, no network, read-only system. Your desktop is not touched.
- **Old `hyprland.conf` themes on Lua-only Hyprland:** configs are translated to `hyprland.lua` on the fly (sources, variables, binds, rules, animations, autostart). Lines without an equivalent are listed, never guessed.
- **Keeps what is yours, adds what is missing:** applying a theme preserves language, keyboard, monitors and your own settings file; if the theme has no − □ ✕ buttons (`hyprbars`) or dock (`nwg-dock-hyprland`, one per screen, with an all-apps grid), Gea adds them in the theme colors. The previous shell is stopped and comes back on rollback.
- **Non-modal Live Demo & Auto-Rollback:** Test themes, desktops, and visual tweaks live via native compositor IPC with a non-modal floating control bar, **`+30 s` extension** synced with `pending.json`, SHA-256 backup manifests, protected hardware layer, and instant TTY rescue (`gea panic`).
- **Customize (6 direct sub-tabs):** Colors & theme, Visual tweaks (`hyprbars` toggle + live test), Dock presets, Keyboard shortcut layers, safe SDDM login theme manager, and decoupled Fun hooks (`fastfetch`, random art).
- **Profiles, dockable layers & pre-install checks:** Save desktop snapshots (with the wallpaper of each screen), toggle independent widgets/docks/themes/icons/cursors, scan missing binaries and *Nerd Fonts* (read-only), and detect overlapping services with clean `SIGTERM` stop and rollback restore.
- **Local AI & Gaming awareness:** Browse GGUF/mobile models with RAM/VRAM badges, resumable HTTP downloads, SHA-256 verification, and MCP-ready hooks. Automatically pauses rotations/effects while games run and supports optional Hyprland gaming performance mode (`hyprctl --batch`, restored via `hyprctl reload`).
- **Full EN/ES localization:** Locale-aware bilingual interface (`es*` → Spanish, otherwise English) across GTK4 and CLI.

## Safety by Design

- **Zero `sudo`:** Gea never elevates privileges, executes third-party installers, or modifies system display managers.
- **Strict path & symlink checks:** Rejects path traversal and symlinks when cloning, reading, backing up, or restoring files.
- **SHA-256 backup manifests:** Every installation creates a verified `manifiesto.json` under `$XDG_DATA_HOME/gea/copias/`.
- **Protected hardware layer:** Local monitors, keyboard/input, and GPU/env settings live in `$XDG_CONFIG_HOME/gea/hardware/` and are re-injected after applying dotfiles.
- **30s auto-rollback & TTY rescue:** A detached watchdog reverts unconfirmed changes automatically. From any TTY, run `gea panic` to restore immediately.

## Installation

### Arch Linux / AUR / CachyOS

A ready-to-use `PKGBUILD` is provided in [`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD) (respects system/CachyOS `RUSTFLAGS`, no hardcoded `target-cpu=native`).

```sh
cd packaging/aur
makepkg -si
```

### Build from source

Requirements: Rust (edition 2021), GTK4 headers, `git`, and `curl`.

```sh
cargo build --release --locked
./target/release/gea
```

## CLI Usage

Everything runs under a single `/usr/bin/gea` binary (intercepted before GTK4 starts):

```sh
gea                            # Open the GTK4 interface
gea --help                     # Bilingual help (EN/ES based on locale)
gea --version                  # Print version
gea --smoke                    # Verify window construction without showing it
gea panic                      # Instant TTY recovery (pending or latest backup)
gea install <id> [--apply] [--hardware] [--auto-rollback]
gea demo <id|folder>           # Try a project in an isolated window
gea save <name>                # Save the current desktop and its wallpapers
gea desktop on|off             # Show your Desktop folder on the wallpaper
gea cursor list|use|get|undo   # Change the mouse cursor and go back
gea import <url>               # Add and clone a public Git repo
gea rotate [--apply]           # Simulate or rotate desktop profile
gea pause                      # Check if a game is currently running
gea colors <dir> [color]       # Analyze dominant wallpaper colors
gea shells [--all | <id>]      # List and inspect full shells
gea window <0xADDR> left|right # Move a window to an adjacent monitor
gea components <dir|--session> # Analyze components offline (no AI)
gea scan [cat] [--search text] # Refresh or search catalog cache
gea flatpak <url>              # Inspect Flathub app metadata without installing
```

## About & License

Created by **pilahito** — [pilahito.org](https://pilahito.org) · [github.com/pilahito/gea](https://github.com/pilahito/gea)

Licensed under **GPL-3.0-only**. See [LICENSE](LICENSE).

## Contributing

Suggest a theme, translate Gea or fix something: see [CONTRIBUTING.md](CONTRIBUTING.md). Everything is reviewed before it goes in.
