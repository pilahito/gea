# Gea

[Español (README.es.md)](README.es.md)

Visual and reversible Linux desktop and dotfiles manager written in Rust + GTK4.

<!-- Replace with a real screenshot or GIF before announcing v1.0.0 -->
<!-- ![Gea screenshot](assets/screenshot.png) -->

## What Gea Does

- **Multi-compositor & multi-source catalog:** Curated shells (`assets/catalogo.json`, offline-ready with refreshable cache) plus public discovery across GitHub, GitLab, Codeberg, AUR, GNOME Extensions, KDE Store, Pling, Flathub, and Lemmy.
- **Supports modern Linux desktops:** Hyprland (`.conf` and `.lua`), Sway, Niri, Umbriel, KDE Plasma, Xfce, LXQt, labwc, Wayfire, and more.
- **Profiles & dockable layers:** Save snapshots of your current desktop (with optional `grim` screenshot), create custom profiles, and toggle independent widgets, docks, themes, icons, cursors, and wallpapers without overwriting your full compositor setup.
- **Pre-install checks:** Read-only scanner for missing binaries and fonts (*Nerd Fonts*) with informational package commands, plus overlapping service detection (bars/shells, docks, notifications, wallpapers) with clean `SIGTERM` stops and rollback restore.
- **Reversible visual customization:** Gaps, borders, rounding, opacity, blur, animations, synced compositor/GTK/Kitty colors, automatic Day/Night schedule, UI scale and preferred monitor hints — always injected **before** the protected hardware block.
- **Gaming awareness:** Defers changes while a game is running and includes an optional Hyprland temporary gaming performance mode (`hyprctl --batch`, restored via `hyprctl reload`).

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
