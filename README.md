# Gea

Gestor de escritorios para Linux, escrito en Rust con GTK4. Gea instala los dotfiles de un repositorio (escritorio completo, widgets o fondos) sin tocar lo que ya tienes: antes de cambiar algo guarda una copia que puedes restaurar.

## Estado

Proyecto en desarrollo. La interfaz incluye una biblioteca persistente, exploración por categorías, importación, control de ventanas y apariencia.

### Explorar y guardar

- Barridas de GitHub, GitLab, Codeberg, AUR, GNOME Extensions, KDE Store, Pling, Flathub y Lemmy en 47 categorías: dotfiles, escritorios, shells, GTK/Qt, iconos, cursores, docks, bloqueo, entrada, mascotas y personajes, asistentes y chats IA, extensiones, animaciones, audio, fuentes, productividad, arranque y más.
- Las fuentes tienen adaptadores de consulta independientes, rotación, paginación y deduplicación. La caché renovable conserva hasta 6.000 fichas; nunca elimina los favoritos de la biblioteca. Pausa entre barridas de 60 s y pausa por proveedor de 15 min ante límites HTTP 429/403. Un fallo de una fuente no impide consultar las demás.
- GitHub, GitLab y Codeberg permiten guardar y descargar repositorios públicos. AUR y otros enlaces se guardan como publicaciones externas; no se ejecutan PKGBUILD ni instaladores de terceros.
- Puedes guardar favoritos sin descargar, descargar posteriormente, ver las capturas incluidas en el repositorio y revisar plataforma, dependencias y licencia declarada. La licencia declarada no equivale a una revisión legal ni a una garantía de que sea software libre.
- La vista Explorar intenta actualizar el catálogo cuando se abre y han pasado seis horas desde la última barrida. También admite barridas manuales y por categoría y fuente. Las peticiones se realizan fuera del hilo GTK, y los filtros reutilizan la caché en memoria.
- GNOME Extensions, KDE Store y Pling muestran publicaciones; Lemmy aporta inspiración de comunidades públicas. Flathub permite revisar e instalar aplicaciones por usuario únicamente desde el remoto oficial ya configurado. Reddit sigue disponible como enlace, pendiente de un acceso autorizado a su API.
- Las comunidades de cualquier plataforma pueden compartir un catálogo JSON declarativo v1, importable desde la interfaz o CLI. No se descargan ni ejecutan los contenidos declarados.

- Búsqueda directa por texto desde «Buscar en plataformas» (no solo filtro de caché) y categorías específicas de Dolphin, Thunar, Nautilus, Nemo, Konsole, Kitty, Ghostty y Noctalia. Dolphin excluye coincidencias típicas del emulador. Barrida real de Dolphin: 44 candidatos (6 fuentes respondieron, Codeberg 429), sin verificación de instalación de los resultados.

### Componentes de cada tema

El analizador Rust sin IA está disponible en «Componentes», al importar un tema y en los elementos descargados de la biblioteca. Ofrece informes en español, inglés, portugués y francés; las pantallas anteriores conservan textos en español. Los textos originales de terceros no se envían a ningún traductor. Ejemplos:

```sh
gea-componentes /ruta/al/tema --lang es
gea-componentes --session --json
gea-barrer --buscar dolphin
gea-mover 0xDIRECCION derecha
```

Distingue **presente en configuración**, indicio, desactivado, no detectado, conflicto y estado vivo. No detectado no equivale a ausente. Noctalia: detecta `dock.toml` y plantillas; Vitreus: consulta únicamente sus hechos nativos conocidos `cdk_on`, `dock_mid`, `iris_on`. Permite activar el dock nativo de Vitreus si está apagado, previa confirmación y copia de `dock-pins.json`; no se probó la inversión sobre la sesión activa. En el repositorio de ejemplo NicholasSebastian/dotfiles detecta Noctalia con dock declarado, sin confirmar controles y con código fuente Chezmoi: bloquea la copia directa de plantillas. No ejecuta Chezmoi ni scripts.

Un proyecto puede publicar `.gea/componentes.json` (versión 1, campos booleanos opcionales `dock`, `botones`, `barra_tareas`); si contradice una configuración reconocida se informa del conflicto. Referencias: [Dock de Noctalia 5.7](https://docs.noctalia.dev/noctalia/v5.7.0/dock/), [atributos Chezmoi](https://www.chezmoi.io/reference/source-state-attributes/).

La página «Ventanas» carga controles de clientes mediante IPC de Hyprland, incluyendo flechas de cambio de monitor. Se ha probado el movimiento real entre dos monitores. No añade barras dentro de clientes ajenos; los plugins de decoración dependen del compositor y su versión.

### Catálogo comunitario abierto

Ejemplo de archivo JSON (los datos de licencia y compatibilidad deben revisarse):

```json
{
  "version": 1,
  "entradas": [
    {
      "nombre": "BongoCat",
      "url": "https://github.com/ayangweb/BongoCat",
      "descripcion": "Mascota de escritorio",
      "categorias": ["mascotas"]
    }
  ]
}
```

Solo admite URLs HTTPS, un máximo de 1.000 publicaciones y 2 MiB por archivo. Las fuentes que no son repositorios reconocidos permanecen como enlaces, no como descargas automáticas. Los catálogos no son módulos ejecutables y no cargan plugins Rust de terceros. Los códigos de categoría se encuentran en `src/explorador.rs`.

Referencias de las APIs: [GitLab Projects](https://docs.gitlab.com/api/projects/), [Forgejo API](https://forgejo.org/docs/latest/user/api-usage/), [AUR RPC](https://wiki.archlinux.org/title/Aurweb_RPC_interface).

### Aplicar y recuperar

- La biblioteca permite revisar destinos y seleccionar carpetas antes de confirmar la instalación. Una dependencia detectada como ausente bloquea la aplicación.
- Los temas GTK, iconos, cursores y carpetas de fuentes reconocidos se pueden instalar en directorios de datos del usuario; su activación debe hacerse por separado.
- El planificador también reconoce extensiones GNOME y widgets KDE Plasma con metadatos explícitos, comprueba los programas locales y la versión de GNOME, y bloquea sustituciones de complementos ejecutables existentes. No los activa. Validación con fixtures; faltan pruebas reales en GNOME y Plasma. Referencias: [GNOME Extensions](https://gjs.guide/extensions/overview/anatomy.html), [Plasma Widgets](https://develop.kde.org/docs/plasma/widget/setup/).
- Se reconocen también configuraciones de labwc, Wayfire, Xfce, LXQt, Plasma, Polybar, Rofi y Mako, incluidas rutas de archivo reconocidas; faltan pruebas reales en esos escritorios. Las configuraciones de formatos desconocidos requieren selección explícita; se rechazan enlaces simbólicos en rutas de instalación.
- Se preparan los archivos antes de modificar el destino, se guarda una copia de lo sustituido y se intenta revertir una instalación fallida. Hay una opción de restaurar copias. No es una transacción resistente a un apagado imprevisto.
- La interfaz sigue automáticamente la paleta pública de Vitreus/Iris si está disponible, o el tema GTK como alternativa. Permite generar una paleta con contraste desde una imagen, un color o un palette.plm; los botones propios se adaptan. Se puede exportar un TOML nuevo compatible con Vitreus y seleccionarlo en Ajustes → Tema → Yours. No cambia decoraciones de terceros ni crea un segundo dock. Iris necesita un fondo válido seleccionado en Vitreus para recalcular automáticamente.

Pendiente: adaptadores de instalación de mascotas, clientes IA, temas de arranque y otros complementos, APIs autorizadas de comunidades y tiendas adicionales, instalación de dependencias con Polkit, integración real con docks de terceros, adaptadores de control de ventanas por compositor y pruebas en más escritorios.

Gea no traduce la configuración de un escritorio a otro. Cada uno usa su propio lenguaje.

## Requisitos

- Rust (edición 2021).
- GTK4 y sus cabeceras del sistema.
- git, para descargar repositorios.
- curl, para consultar APIs públicas.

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
- `gea-barrer [categoría] [--fuente github|gitlab|codeberg|aur|gnome|kde-store|pling|flathub|lemmy]`: actualiza el catálogo sin instalar (por ejemplo `gea-barrer mascotas` o `gea-barrer ia --fuente github`).
- `gea-barrer --importar-catalogo /ruta/catalogo.json`: incorpora metadatos de un catálogo comunitario.
- `gea-revisar-flatpak <url de Flathub>`: revisión de identificador, remoto de usuario y permisos sin instalar.
- `gea-importar <url>`: añade y descarga un repositorio público de GitHub, GitLab o Codeberg.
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
- `src/proveedores.rs`: adaptadores de APIs y formato declarativo.
- `src/origen.rs`: validación e identidades de fuentes.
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

## Acerca de

Creado por **pilahito**.
- Web: https://pilahito.org
- GitHub: https://github.com/pilahito
- Repositorio: https://github.com/pilahito/gea

## Licencia

GPL-3.0-only. Ver [LICENSE](LICENSE).

## Primera fase: Gea multi-escritorio y control de ventanas

- **Importar dotfiles**: una URL de repositorio público compatible se descarga en la biblioteca con estado no verificado; una ruta local se inspecciona directamente. Una lista de plataformas, motores y destinos previstos permite decidir qué instalar. No se ejecutan instaladores y no se cambia la configuración en esta pantalla. Los formatos desconocidos se presentan en un inventario sin prometer compatibilidad. La instalación existente por CLI sigue siendo independiente.
- **Ventanas**: en Hyprland 0.57 con configuración Lua, se enumeran las ventanas por IPC. Los botones actúan sobre la ventana seleccionada por dirección; minimizar la mantiene abierta en `special:gea-minimizadas`. Restaurar la devuelve al workspace normal activo; no es minimización nativa ni guarda el workspace anterior. El control de otras sesiones queda sin activar hasta implementar y verificar el adaptador correspondiente.
- **Barra propia de Gea**: los controles −, □, ✕ son widgets del contenido GTK4. La cabecera queda fuera del área desplazable y la navegación se recoge automáticamente por debajo de 760 px de ancho; ☰ permite mostrarla u ocultarla. En Hyprland se usan los dispatchers Lua para minimizar y maximizar Gea; en otros escritorios se solicitan las operaciones GTK4, que dependen del compositor. No se inyectan decoraciones en otras aplicaciones.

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

El lanzador `data/io.pilahito.Gea.desktop` permite localizar Gea desde el buscador de aplicaciones y fijarlo al dock nativo. Una vez instalada una compilación de esta rama (no antes), puedes instalar el lanzador en `$HOME/.local/share/applications/`. En Vitreus, fija Gea desde el lanzador con clic derecho. Un nuevo lanzamiento de Gea recupera su propia ventana del workspace especial si estaba allí; no crea otra ventana. No cambia el comportamiento de los iconos de otras aplicaciones. En Vitreus dev, el dock actual muestra accesos fijados, no un listado integrado de ventanas. El relanzamiento único de Gea se ha probado mediante un bus D-Bus de laboratorio (no un clic directo en el dock).

### Validación en CachyOS / Hyprland 0.57.2

- Prueba visible en mosaico a 459 × 489 px: los tres controles caben; maximizar (estado IPC 1), restaurar (estado 0), minimizar a `special:gea-minimizadas`, recuperar y cerrar funcionan. Se admite que un workspace especial no tiene `id`.
- Volver a lanzar Gea recupera el mismo PID y dirección de ventana, sin crear otra instancia (bus D-Bus aislado; avisos de portales de ese entorno).
- Al sustituir una **copia de laboratorio** de la paleta Vitreus por una azul, Gea repinta en vivo la cabecera, los botones y el contenido. No se modificó el fondo real ni se verificó la regeneración de Iris sin su daemon de fondos.

Cuando un repositorio no incluye un compositor o motor conocido pero sí una única raíz `.config`, Gea lista las carpetas como no verificadas y solo las permite con `gea-instalar <id> --carpetas nombre` (simulación por defecto). Si hay varias raíces o ninguna, no elige automáticamente. Nunca añade los gestores de inicio de sesión a este plan y evita seguir enlaces simbólicos al recorrer las carpetas.
