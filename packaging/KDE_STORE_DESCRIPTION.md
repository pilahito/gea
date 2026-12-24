**Gea** is a fast, autonomous Linux desktop customization manager written in **Rust + GTK4**, distributed as a single native binary (~5.5 MB) with zero heavy external runtimes.

### Key Features
- **Live Preview with Auto-Rollback:** Test themes, desktops, widgets, and docks live via native compositor IPC (Hyprland IPC + extensible KDE/KWin, Sway, and Niri reload) with a countdown timer and automatic safety rollback.
- **Curated Offline-Ready Explorer:** Browse Desktops/Shells, Widgets, Bars & Docks, Wallpapers, GTK Themes, Icons, Cursors, and Community Launchers — all pre-populated with verified open-source repositories and license filtering.
- **Built-in Local AI Manager:** Discover and download `.gguf` models (including ultra-light mobile/edge models) and local runtimes (`llama.cpp`, `Ollama`, `whisper.cpp`, `Piper`, `KoboldCpp`) with automatic RAM/VRAM compatibility badges, resumable HTTP downloads, SHA-256 verification, and a quick local test console.
- **Safe Profile & Dotfiles Installer:** Grouped summary of new vs. overwritten configs, automatic backups, synchronized "Select All", and non-blocking optional dependency warnings.
- **Standard vs. Advanced Mode:** Keep the daily UI clean while unlocking SDDM login theme management (safe backup mode), dock presets (macOS floating, side dock, minimalist bar, floating islands), keyboard shortcut profiles, and decoupled "Fun" hooks (`fastfetch`, random boot/terminal art).

---

### Español
**Gea** es un gestor modular y visual de personalización para Linux desarrollado en **Rust y GTK4** en un único binario nativo ligero (~5,5 MB). Incluye **vista previa en vivo con auto-rollback**, catálogo curado offline (escritorios, widgets, docks, fondos, temas, iconos, cursores e **IA local** con detección de RAM/VRAM y descargas reanudables), instalación segura de perfiles con respaldo automático y opciones avanzadas para SDDM, atajos de teclado y ganchos de diversión.

### Installation
1. Download the latest release tarball (`v1.1.0+`) or build from source with `cargo build --release --locked`.
2. Arch Linux / CachyOS: `PKGBUILD` included under `packaging/aur/` (`gea` and `gea-bin`).
3. Source & releases: `https://github.com/pilahito/gea`
