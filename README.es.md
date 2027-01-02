# Gea

[English (README.md)](README.md)

Gestor visual y reversible de escritorios y dotfiles para Linux, escrito en Rust + GTK4.

<!-- Sustituye por una captura o GIF real antes de publicar v1.0.0 -->
![Captura de Gea](assets/screenshot.png)

## Qué hace Gea

- **Catálogo multi-compositor y multifuente:** Fichas curadas en `assets/catalogo.json` (embebidas para modo offline y refrescables en caché), incluyendo Vitreus, illogical-impulse, Caelestia, DMS, Serpantinum, Ryoku y Caparazón Shell, además de búsqueda pública en GitHub, GitLab, Codeberg, AUR, GNOME Extensions, KDE Store, Pling, Flathub y Lemmy.
- **Múltiples escritorios Linux:** Hyprland (`.conf` y `.lua`), Sway, Niri, Umbriel, KDE Plasma, Xfce, LXQt, labwc, Wayfire y más.
- **Vista previa aislada:** «Ver cómo queda» arranca el proyecto entero en un Hyprland dentro de una ventana (necesita `bubblewrap`): carpeta personal desechable, sin red y con el sistema en solo lectura. Tu escritorio no se toca.
- **Temas antiguos con `hyprland.conf`:** si tu Hyprland solo lee Lua, Gea traduce la configuración al vuelo (archivos incluidos, variables, atajos, reglas, animaciones y arranque). Lo que no tiene equivalente se lista, no se inventa.
- **Conserva lo tuyo y añade lo que falte:** al aplicar un tema se mantienen idioma, teclado, monitores y tu archivo de ajustes; si el tema no trae botones − □ ✕ (`hyprbars`) o dock (`nwg-dock-hyprland`, uno por pantalla, con cuadrícula de todas las aplicaciones), Gea los pone con los colores del tema. El shell anterior se apaga y vuelve al revertir.
- **Perfiles propios y capas acoplables:** Guarda copias del escritorio actual (con el fondo de cada pantalla), crea perfiles personalizados y activa/desactiva widgets, docks, temas, iconos, cursores y fondos sin sobrescribir todo el compositor.
- **Comprobaciones antes de instalar:** Analizador en solo lectura de programas en `PATH` y fuentes (*Nerd Fonts*) con comandos informativos del gestor de paquetes, además de detector de servicios solapados (barras/shells, docks, notificaciones, fondos) con parada limpia (`SIGTERM`) y relanzado en rollback.
- **Personalización visual reversible:** Gaps, borde, redondeo, opacidad, blur, animaciones, colores sincronizados (compositor / GTK / Kitty), alternancia automática Día/Noche, escala preferida y monitor objetivo — inyectados siempre **antes** del bloque de hardware.
- **Conciencia de juegos:** Pospone cambios cuando hay un juego abierto e incluye modo rendimiento temporal opcional para Hyprland (`hyprctl --batch` en memoria, restaurado con `hyprctl reload`).

## Robot local: personalización y vigilia
Desde su chat, sin un modelo de IA para las acciones conocidas:
- «Llámate Canela», «¿Cómo te llamas?», «¿Qué puedes hacer?».
- «Pon voz dulce», «pon voz tranquila», «pon voz animada» o «pon voz natural». Se ajustan tono y velocidad, manteniendo el volumen y el modelo Piper instalado. El resultado depende de la voz instalada.
- «¿Qué voces tienes?», «elige la voz Luna» (si existe), «usa el modelo de voz nombre-exacto» (pares ONNX/JSON locales; no se descargan ni se verifica la calidad acústica).
- «Desactiva la suspensión» o «mantén el PC despierto»: Gea solicita un inhibidor de suspensión de logind durante hasta una hora. «Estado de vigilia» lo consulta y «vuelve a activar la suspensión» lo libera. No altera el perfil de energía, el bloqueo de pantalla, el apagado del monitor ni otros inhibidores. Solo confirma el bloqueo tras verificarlo; la prueba en la sesión física es necesaria.
- Agenda ligera: «recuérdame en 10 minutos beber agua», «temporizador de 5 minutos», «pomodoro» (25 min), «descanso de pomodoro» (5 min), «mis recordatorios», «cancela recordatorio 123456». Los temporizadores transitorios de systemd llaman a Gea solo al vencer; no se mantiene una IA ni un demonio de Gea en ejecución. No despiertan el equipo. Funcionan en la sesión actual, no se reprograman automáticamente al reiniciar. Los textos se conservan en archivos privados locales; al mostrar el aviso se eliminan. «Qué fecha es» y «tiempo encendido del PC» son lecturas locales.
- Los ajustes de nombre y voz se guardan localmente, sin cambiar la configuración de los otros programas.
- Integración de paneles: `gea robot settings` incluye `nombre` y `perfiles_voz`; `gea robot name <nombre>`, `gea robot voices`, `gea robot voice-style <natural|dulce|serena|animada>`, `gea robot voice <nombre>` y `gea robot voice-model <nombre>`. La ventana instalada del robot debe consumir estos campos para personalizar su título.

## Seguridad por diseño

- **Cero `sudo`:** Gea nunca eleva privilegios, no ejecuta instaladores de terceros ni modifica gestores de inicio de sesión.
- **Protección contra path traversal y symlinks:** Valida con `symlink_metadata()` al clonar, leer, respaldar y restaurar.
- **Manifiestos SHA-256:** Cada instalación guarda un `manifiesto.json` verificable en `$XDG_DATA_HOME/gea/copias/`.
- **Capa de hardware intocable:** Monitores, teclado/input y variables GPU/entorno viven en `$XDG_CONFIG_HOME/gea/hardware/` y se reinyectan tras aplicar dotfiles.
- **Auto-rollback de 30 s y rescate en TTY:** Un proceso guardián desacoplado revierte los cambios si no se confirman. Desde cualquier TTY, ejecuta `gea panic`.

## Instalación

### Arch Linux / AUR / CachyOS

El paquete estándar está en [`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD) (respeta los `RUSTFLAGS` del sistema y de CachyOS sin fijar `target-cpu=native`).

```sh
cd packaging/aur
makepkg -si
```

### Compilar desde fuente

Requisitos: Rust (edición 2021), cabeceras de GTK4, `git` y `curl`.

```sh
cargo build --release --locked
./target/release/gea
```

## Uso por terminal

Todo vive bajo el único binario `/usr/bin/gea` (interceptado antes de iniciar GTK4):

```sh
gea                              # Abre la interfaz GTK4
gea --help                       # Ayuda bilingüe (ES/EN según locale)
gea --version                    # Muestra la versión
gea --smoke                      # Verifica arranque de ventana sin mostrarla
gea panic                        # Rescate instantáneo en TTY
gea demo <id|carpeta>          # Prueba un proyecto en una ventana aislada
gea save <nombre>              # Guarda el escritorio actual y sus fondos
gea desktop on|off             # Muestra tu carpeta Escritorio sobre el fondo
gea cursor list|use|get|undo   # Cambia el cursor del ratón y vuelve al anterior
gea install <id> [--aplicar] [--hardware] [--auto-rollback]
gea import <url>                 # Añade y clona un repositorio público
gea rotate [--aplicar]           # Simula o rota escritorio
gea pause                        # Comprueba si hay un juego abierto
gea colors <dir> [color]         # Analiza colores dominantes de fondos
gea shells [--todos | <id>]      # Lista e inspecciona shells completos
gea window <0xDIR> <lado>        # Mueve una ventana a otro monitor
gea components <dir|--session>   # Diagnostica componentes sin IA
gea scan [cat] [--buscar txt]    # Actualiza o busca en el catálogo
gea flatpak <url>                # Revisa permisos de Flathub sin instalar
```

## Acerca de y licencia

Creado por **pilahito** — [pilahito.org](https://pilahito.org) · [github.com/pilahito/gea](https://github.com/pilahito/gea)

Licencia **GPL-3.0-only**. Ver [LICENSE](LICENSE).

## Participar

Propón un tema, traduce Gea o arregla algo: mira [CONTRIBUTING.md](CONTRIBUTING.md). Todo se revisa antes de entrar.
