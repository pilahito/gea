# Gea

Gestor de escritorios para Linux, escrito en Rust con GTK4. Gea instala los dotfiles de un repositorio (escritorio completo, widgets o fondos) sin tocar lo que ya tienes: antes de cambiar algo guarda una copia que puedes restaurar.

## Estado

Proyecto en desarrollo. La interfaz incluye una biblioteca persistente, exploración por categorías, importación, control de ventanas y apariencia.

### Explorar y guardar

- Barridas de GitHub en 20 categorías: Hyprland, Niri, Sway, X11, KDE, GNOME, otros escritorios, shells, widgets, GTK, Qt, iconos, cursores, docks, lanzadores, fondos, bloqueo, entrada, terminal y fuentes.
- Las búsquedas se reparten entre categorías y páginas, evitando repositorios duplicados. Se conservan hasta 1.500 resultados en el catálogo local. Se respeta una pausa entre barridas.
- Puedes guardar favoritos sin descargar, descargar posteriormente, ver las capturas incluidas en el repositorio y revisar idioma, plataforma, dependencias y licencia declarada. La licencia declarada no equivale a una revisión legal ni a una garantía de que sea software libre.
- La vista Explorar intenta actualizar el catálogo cuando se abre y han pasado seis horas desde la última barrida. También admite barridas manuales y por categoría.
- Reddit se abre como fuente comunitaria externa; la búsqueda automática de Reddit necesita una integración autorizada con su API.
- No se ejecutan scripts de instalación de terceros al buscar, guardar o descargar.

### Aplicar y recuperar

- La biblioteca permite revisar destinos y seleccionar carpetas antes de confirmar la instalación. Una dependencia detectada como ausente bloquea la aplicación.
- Los temas GTK, iconos y cursores reconocidos se pueden instalar en directorios de datos del usuario; su activación debe hacerse por separado.
- Las configuraciones de formatos desconocidos requieren selección explícita; se rechazan enlaces simbólicos en rutas de instalación.
- Se preparan los archivos antes de modificar el destino, se guarda una copia de lo sustituido y se intenta revertir una instalación fallida. Hay una opción de restaurar copias. No es una transacción resistente a un apagado imprevisto.
- La interfaz permite elegir paletas persistentes, incluyendo el tema del sistema; los botones de la ventana propia siguen la paleta. No modifica las decoraciones de terceros.

Pendiente: adaptadores de instalación para más tipos de complementos, autorización de Reddit, instalación de dependencias con Polkit, integración real con docks de terceros, adaptación automática de paletas y pruebas en más escritorios.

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
- `gea-barrer [categoría]`: actualiza el catálogo sin instalar nada (por ejemplo `gea-barrer docks`).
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

Gea no ejecuta comandos con `sudo` en la nueva biblioteca. La integración de acciones privilegiadas con Polkit aún está pendiente de validación; no se ejecutan ni se reinicia el sistema automáticamente.

## Dónde guarda sus datos

En `~/.local/share/gea/`:
- `biblioteca.json`: los repositorios que has añadido.
- `explorador.json`: catálogo y progreso de las barridas.
- La apariencia se guarda también de forma persistente.

Se respetan las ubicaciones XDG cuando se definen.
- `repos/`: los repositorios descargados.
- `copias/`: las copias de seguridad de cada instalación.

## Estructura del código

- `src/main.rs`: ventana GTK4 y sus páginas.
- `src/estilo.css`: hoja de estilos de la interfaz, cargada desde `main.rs`.
- `src/explorador.rs`: catálogo persistente y barridas rotativas.
- `src/galeria.rs`: guardar, descargar, favoritos y capturas locales.
- `src/complementos.rs`: detección de temas, cursores e iconos.
- `src/ui_tienda.rs`, `src/ui_apariencia.rs`: biblioteca, exploración y paletas.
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
