# Gea

Gestor de escritorios para Linux, escrito en Rust con GTK4. Gea instala los dotfiles de un repositorio (escritorio completo, widgets o fondos) sin tocar lo que ya tienes: antes de cambiar algo guarda una copia que puedes restaurar.

## Estado

Proyecto en fase temprana.

Funciona:
- Detecta la plataforma de un repositorio: Hyprland, Sway, Niri, river, i3, bspwm, awesome, Qtile y Openbox.
- `gea-shells`: lista los shells completos de la comunidad que funcionan en tu compositor, con el comando oficial para instalarlos, probarlos y quitarlos. Solo informa: no instala nada ni pide contraseña.
- Detecta el motor de shell que usa: Quickshell, pleamar, EWW, AGS, Ignis y Waybar. Un repositorio que solo trae un shell (sin compositor) se puede instalar en cualquier compositor. Si el motor no está instalado, Gea avisa; instalarlo queda para ti, con tu gestor de paquetes.
- Instala por consola, con copia de seguridad y opción de deshacer.
- Simula por defecto: no cambia nada hasta que añades `--aplicar`.
- Detecta juegos abiertos y pospone los cambios mientras juegas.
- Tiene una ventana GTK4 con sus páginas y la hoja de estilos aplicada. Todavía no está verificada en pantalla.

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

Ejecutar las pruebas:

```
cargo test --lib
```

Herramientas de consola:
- `gea-importar <url>`: añade un repositorio de GitHub y lo descarga.
- `gea-instalar <id>`: simula la instalación. Añade `--carpetas waybar,kitty` para elegir carpetas concretas, `--aplicar` para instalar y `--deshacer <copia>` para volver atrás.
- `gea-rotar`: simula el cambio de escritorio. Con `--aplicar` lo hace de verdad.
- `gea-colores` y `gea-pausa`: utilidades de color y de detección de juegos.

## Cómo funciona la instalación

1. Gea busca la carpeta de configuración de la plataforma dentro del repositorio.
2. Si el repositorio tiene una carpeta `.config`, copia sus carpetas. Si no la tiene, solo copia la carpeta de la plataforma y lista el resto como dudoso, para no tocar nada que no sea configuración.
3. Antes de reemplazar algo en `~/.config`, lo mueve a una carpeta de copias.
4. Con `--deshacer <copia>` devuelve lo que había.
5. Las carpetas de la pantalla de inicio (greetd, sddm, lightdm, gdm) nunca se instalan solas. Gea las lista como «requiere administrador». Tú decides cómo aplicarlas, con tus propios permisos.

Gea no ejecuta comandos con `sudo`. Las acciones que necesitan permisos de administrador se piden con el diálogo de Polkit.

## Dónde guarda sus datos

En `~/.local/share/gea/`:
- `biblioteca.json`: los repositorios que has añadido.
- `repos/`: los repositorios descargados.
- `copias/`: las copias de seguridad de cada instalación.

## Estructura del código

- `src/main.rs`: ventana GTK4 y sus páginas.
- `src/estilo.css`: hoja de estilos de la interfaz, cargada desde `main.rs`.
- `src/biblioteca.rs`: lista de repositorios guardada en disco.
- `src/plataforma.rs`: detecta la plataforma de un repositorio.
- `src/catalogo.rs`: catálogo de shells completos (Vitreus, end-4, Caelestia, DMS, Serpantinum) y detección del compositor actual.
- `src/motor.rs`: detecta el motor de shell (Quickshell, pleamar, EWW, AGS, Ignis, Waybar) y si está instalado.
- `src/instalar.rs`: planifica, aplica y deshace la instalación.
- `src/juego.rs`: detecta juegos abiertos, con Hyprland o mirando los procesos.
- `src/pausa.rs`: detección de juegos mediante las ventanas de Hyprland.
- `src/rotar.rs`: decide qué escritorio cambiar.
- `src/descubrir.rs` y `src/busqueda.rs`: búsqueda de repositorios en GitHub.
- `src/buscar.rs`: construye las consultas y ordena resultados.
- `src/importar.rs`: descarga y analiza repositorios.
- `src/compat.rs`: convierte configuración de Hyprland antiguo a Lua. Pendiente de probar con perfiles reales.
- `src/color.rs`, `src/tema.rs`, `src/etiquetas.rs`: colores, temas y etiquetas de fondos.
- `src/modelos.rs`: catálogo de modelos de reconocimiento de imágenes. Gea no incluye los pesos.
- `src/idioma.rs`: traducción, desactivada por defecto.
- `src/vista.rs`: estilo ventana o libro, y transiciones.
- `src/fuentes.rs`: fuentes de fondos de pantalla y cómo se acceden.

## Licencia

Pendiente de elegir.

## Primera fase: Gea multi-escritorio y control de ventanas

- **Importar dotfiles**: una URL de GitHub se descarga en la biblioteca con estado no verificado; una ruta local se inspecciona directamente. Una lista de plataformas, motores y destinos previstos permite decidir qué instalar. No se ejecutan instaladores y no se cambia la configuración en esta pantalla. Los formatos desconocidos se presentan en un inventario sin prometer compatibilidad. La instalación existente por CLI sigue siendo independiente.
- **Ventanas**: en Hyprland 0.57 con configuración Lua, se enumeran las ventanas por IPC. Los botones actúan sobre la ventana seleccionada por dirección; minimizar la mantiene abierta en `special:gea-minimizadas`. Restaurar la devuelve al workspace normal activo; no es minimización nativa ni guarda el workspace anterior. El control de otras sesiones queda sin activar hasta implementar y verificar el adaptador correspondiente.
- **Barra propia de Gea**: los controles −, □, ✕ son widgets del contenido GTK4. En Hyprland se usan los dispatchers Lua para minimizar y maximizar Gea; en otros escritorios se solicitan las operaciones GTK4, que dependen del compositor. No se inyectan decoraciones en otras aplicaciones.

### Integración opcional con Hyprland 0.57

Sin modificar el escritorio automáticamente. En `~/.config/hypr/hyprland.lua` se puede agregar esta regla (guardar una copia previa):

```lua
hl.window_rule({
    name = "gea-floating",
    match = { class = [[^io\.pilahito\.Gea$]] },
    float = true,
    center = true,
})
```

Para recuperar la ventana de Gea minimizada, el usuario puede reservar una combinación que no tenga asignada:

```lua
hl.bind("SUPER + ALT + G", hl.dsp.workspace.toggle_special("gea-minimizadas"))
```

También puede ejecutarse desde una terminal:

```sh
hyprctl dispatch 'hl.dsp.workspace.toggle_special("gea-minimizadas")'
```

Vitreus debe conservar su dock existente. Gea no crea una segunda barra en esta fase. El listado de ventanas de Gea no está aún integrado en el dock de Vitreus; se necesita un adaptador específico para restaurar ventanas al pulsar sus iconos.

Referencias: https://wiki.hypr.land/0.57.0/configuring/core/rules/window-rules/ y https://wiki.hypr.land/0.57.0/configuring/core/dispatchers/.

El lanzador `data/io.pilahito.Gea.desktop` permite localizar Gea desde el buscador de aplicaciones y fijarlo al dock nativo. Una vez instalada una compilación de esta rama (no antes), puedes instalar el lanzador en `$HOME/.local/share/applications/`. En Vitreus, fija Gea desde el lanzador con clic derecho. Un nuevo lanzamiento de Gea recupera su propia ventana del workspace especial si estaba allí; no crea otra ventana. No cambia el comportamiento de los iconos de otras aplicaciones.

Cuando un repositorio no incluye un compositor o motor conocido pero sí una única raíz `.config`, Gea lista las carpetas como no verificadas y solo las permite con `gea-instalar <id> --carpetas nombre` (simulación por defecto). Si hay varias raíces o ninguna, no elige automáticamente. Nunca añade los gestores de inicio de sesión a este plan y evita seguir enlaces simbólicos al recorrer las carpetas.
