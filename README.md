# Gea

Gestor de escritorios para Linux, escrito en Rust con GTK4. Gea instala los dotfiles de un repositorio (escritorio completo, widgets o fondos) sin tocar lo que ya tienes: antes de cambiar algo guarda una copia que puedes restaurar.

## Estado

Proyecto en fase temprana.

Funciona:
- Detecta la plataforma de un repositorio: Hyprland, Sway, Niri, river, i3, bspwm, awesome, Qtile y Openbox.
- Instala por consola, con copia de seguridad y opción de deshacer.
- Simula por defecto: no cambia nada hasta que añades `--aplicar`.
- Detecta juegos abiertos y pospone los cambios mientras juegas.
- Tiene una ventana GTK4 con sus páginas. Todavía no está verificada en pantalla.

Pendiente:
- Botón "Instalar" en la ventana.
- Guardado de ajustes.
- Descarga de modelos de reconocimiento de imágenes.
- Pruebas con más escritorios reales.

Gea no traduce la configuración de un escritorio a otro. Cada uno usa su propio lenguaje.

## Requisitos

- Rust (edición 2021).
- GTK4 y sus cabeceras del sistema.
- git, para descargar repositorios.

## Uso

Compilar:

```
cargo build
```

Abrir la ventana:

```
cargo run --bin gea
```

Comprobar que la ventana arranca, sin mostrarla:

```
cargo run --bin gea -- --smoke
```

Herramientas de consola:
- `gea-importar <url>`: añade un repositorio de GitHub y lo descarga.
- `gea-instalar <id>`: simula la instalación. Añade `--carpetas waybar,kitty` para elegir carpetas concretas, `--aplicar` para instalar y `--deshacer <copia>` para volver atrás.
- `gea-rotar`: simula el cambio de escritorio. Con `--aplicar` lo hace de verdad.
- `gea-colores` y `gea-pausa`: utilidades de color y de detección de juegos.

Gea no ejecuta comandos con `sudo`. Las acciones que necesitan permisos de administrador se piden con el diálogo de Polkit.

## Licencia

Pendiente de elegir.
