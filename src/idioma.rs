//! Idioma de Gea (Configuración): textos de la interfaz por catálogo (sin IA, coste cero)
//! y traducción opcional del contenido de terceros (descripciones de repositorios) con caché.
//!
//! Por defecto NO se envía ningún texto a internet: el motor por defecto es `Ninguno`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Motor {
    /// No traduce: se muestra el texto original.
    #[default]
    Ninguno,
    /// Motor local sin LLM (por verificar cuál se integra).
    Local,
    /// Servicio en línea: envía el texto fuera del PC. Solo si el usuario lo activa.
    EnLinea,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ajustes {
    pub idioma: String,
    pub motor: Motor,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            idioma: "es".into(),
            motor: Motor::Ninguno,
        }
    }
}

/// Catálogo de textos de la interfaz: clave -> texto. Si falta, cae al español y luego a la clave.
#[derive(Debug, Default)]
pub struct Catalogo {
    pub elegido: HashMap<String, String>,
    pub base_es: HashMap<String, String>,
}

impl Catalogo {
    pub fn t<'a>(&'a self, clave: &'a str) -> &'a str {
        self.elegido
            .get(clave)
            .or_else(|| self.base_es.get(clave))
            .map(String::as_str)
            .unwrap_or(clave)
    }
}

/// Hash FNV-1a de 64 bits: estable entre versiones, apto para claves de caché en disco.
pub fn fnv1a(texto: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in texto.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Cache {
    pub entradas: HashMap<String, String>,
}

/// Traduce `texto` según los ajustes. `motor_fn` hace la traducción real (inyectable y probable).
/// Devuelve el original si el motor es `Ninguno`, si el idioma coincide con el de origen
/// o si el motor falla: nunca inventa una traducción.
pub fn traducir<F>(a: &Ajustes, origen: &str, texto: &str, cache: &mut Cache, motor_fn: F) -> String
where
    F: FnOnce(&str, &str) -> Result<String, String>,
{
    if a.motor == Motor::Ninguno || a.idioma == origen || texto.trim().is_empty() {
        return texto.to_string();
    }
    let clave = format!("{:?}:{}:{:016x}", a.motor, a.idioma, fnv1a(texto));
    if let Some(hecho) = cache.entradas.get(&clave) {
        return hecho.clone();
    }
    match motor_fn(texto, &a.idioma) {
        Ok(t) => {
            cache.entradas.insert(clave, t.clone());
            t
        }
        Err(_) => texto.to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::Cell;

    fn ajustes(motor: Motor, idioma: &str) -> Ajustes {
        Ajustes {
            idioma: idioma.into(),
            motor,
        }
    }

    #[test]
    fn por_defecto_no_traduce_ni_envia_nada() {
        let llamadas = Cell::new(0);
        let mut c = Cache::default();
        let r = traducir(&Ajustes::default(), "en", "hello", &mut c, |_, _| {
            llamadas.set(llamadas.get() + 1);
            Ok("hola".into())
        });
        assert_eq!(r, "hello");
        assert_eq!(llamadas.get(), 0);
    }

    #[test]
    fn usa_cache_la_segunda_vez() {
        let llamadas = Cell::new(0);
        let mut c = Cache::default();
        let a = ajustes(Motor::Local, "es");
        for _ in 0..2 {
            let r = traducir(&a, "en", "hello", &mut c, |_, _| {
                llamadas.set(llamadas.get() + 1);
                Ok("hola".into())
            });
            assert_eq!(r, "hola");
        }
        assert_eq!(llamadas.get(), 1);
    }

    #[test]
    fn si_el_motor_falla_devuelve_el_original() {
        let mut c = Cache::default();
        let r = traducir(
            &ajustes(Motor::EnLinea, "es"),
            "en",
            "hello",
            &mut c,
            |_, _| Err("sin red".into()),
        );
        assert_eq!(r, "hello");
        assert!(c.entradas.is_empty());
    }

    #[test]
    fn catalogo_cae_a_espanol_y_luego_a_la_clave() {
        let mut cat = Catalogo::default();
        cat.base_es.insert("inicio".into(), "Inicio".into());
        cat.elegido.insert("tareas".into(), "Tasks".into());
        assert_eq!(cat.t("tareas"), "Tasks");
        assert_eq!(cat.t("inicio"), "Inicio");
        assert_eq!(cat.t("otra"), "otra");
    }
}

/// Idiomas de la interfaz. Español e inglés están completos y van dentro del programa; los demás
/// salen de `assets/idiomas/<código>.json`, y lo que les falte se muestra en inglés.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Idioma {
    #[default]
    Es,
    En,
    Pt,
    Fr,
    Ur,
    Id,
    Zh,
    Ja,
    Ru,
}
impl Idioma {
    pub const TODOS: [Self; 9] = [
        Self::Es,
        Self::En,
        Self::Ur,
        Self::Id,
        Self::Zh,
        Self::Ja,
        Self::Ru,
        Self::Pt,
        Self::Fr,
    ];
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Pt => "pt",
            Self::Fr => "fr",
            Self::Ur => "ur",
            Self::Id => "id",
            Self::Zh => "zh",
            Self::Ja => "ja",
            Self::Ru => "ru",
        }
    }
    /// Nombre del idioma escrito en ese idioma.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
            Self::Pt => "Português",
            Self::Fr => "Français",
            Self::Ur => "اردو",
            Self::Id => "Bahasa Indonesia",
            Self::Zh => "中文",
            Self::Ja => "日本語",
            Self::Ru => "Русский",
        }
    }
    pub fn desde(c: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|i| i.codigo() == c)
    }
    pub fn de_derecha_a_izquierda(self) -> bool {
        self == Self::Ur
    }
    pub fn elegir<'a>(self, es: &'a str, en: &'a str, pt: &'a str, fr: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::Pt => pt,
            Self::Fr => fr,
            _ => en,
        }
    }
}

/// Traducciones aportadas por la comunidad, embebidas al compilar.
const COMUNIDAD: &[(Idioma, &str)] = &[
    (Idioma::Ur, include_str!("../assets/idiomas/ur.json")),
    (Idioma::Id, include_str!("../assets/idiomas/id.json")),
    (Idioma::Zh, include_str!("../assets/idiomas/zh.json")),
    (Idioma::Ja, include_str!("../assets/idiomas/ja.json")),
    (Idioma::Ru, include_str!("../assets/idiomas/ru.json")),
];

type Textos = HashMap<String, String>;

fn textos_comunidad(idioma: Idioma) -> Option<&'static Textos> {
    static CARGADOS: std::sync::OnceLock<Vec<(Idioma, Textos)>> = std::sync::OnceLock::new();
    CARGADOS
        .get_or_init(|| {
            COMUNIDAD
                .iter()
                .map(|(i, t)| (*i, serde_json::from_str(t).unwrap_or_default()))
                .collect()
        })
        .iter()
        .find(|(i, _)| *i == idioma)
        .map(|(_, t)| t)
}

pub fn ruta_ajustes() -> std::path::PathBuf {
    crate::biblioteca::ruta_datos().with_file_name("idioma.json")
}
pub fn cargar_ajustes() -> Ajustes {
    std::fs::read(ruta_ajustes())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn guardar_idioma(i: Idioma) -> Result<(), String> {
    let mut a = cargar_ajustes();
    a.idioma = i.codigo().into();
    crate::biblioteca::guardar_json(&ruta_ajustes(), &a)
}

/// `es*` -> español; los idiomas con traducción de la comunidad, el suyo; el resto -> inglés.
pub fn idioma_desde_locale(locale: &str) -> Idioma {
    let l = locale.trim().to_ascii_lowercase();
    let codigo = l.split(['_', '.', '@', '-']).next().unwrap_or("");
    match Idioma::desde(codigo) {
        // Portugués y francés solo existen en el diagnóstico de componentes.
        Some(Idioma::Pt | Idioma::Fr) | None => Idioma::En,
        Some(i) => i,
    }
}

/// Resuelve el idioma de la interfaz dando prioridad a `LC_ALL`, `LC_MESSAGES` y `LANG`.
pub fn idioma_desde_vars(
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Idioma {
    for v in [lc_all, lc_messages, lang].into_iter().flatten() {
        let t = v.trim();
        if !t.is_empty() {
            return idioma_desde_locale(t);
        }
    }
    Idioma::En
}

pub fn idioma_sistema() -> Idioma {
    idioma_desde_vars(
        std::env::var("LC_ALL").ok().as_deref(),
        std::env::var("LC_MESSAGES").ok().as_deref(),
        std::env::var("LANG").ok().as_deref(),
    )
}

/// Elige entre el texto español y el inglés según el idioma del sistema.
pub fn dos<'a>(es: &'a str, en: &'a str) -> &'a str {
    if es_espanol() {
        es
    } else {
        en
    }
}

/// Idioma de toda la interfaz: el elegido en Configuración o, si no se eligió, el del sistema.
/// Se fija al arrancar.
pub fn idioma_interfaz() -> Idioma {
    static ELEGIDO: std::sync::OnceLock<Idioma> = std::sync::OnceLock::new();
    *ELEGIDO.get_or_init(|| {
        if ruta_ajustes().is_file() {
            if let Some(i) = Idioma::desde(&cargar_ajustes().idioma) {
                return i;
            }
        }
        idioma_sistema()
    })
}

pub fn es_espanol() -> bool {
    idioma_interfaz() == Idioma::Es
}

/// Catálogo embebido de textos principales de la interfaz (clave -> `(es, en)`).
pub const TEXTOS_UI: &[(&str, &str, &str)] = &[
    // Pestañas principales
    ("tab.catalogo", "Catálogo", "Catalog"),
    ("tab.biblioteca", "Biblioteca", "Library"),
    ("tab.personalizar", "Personalizar", "Customize"),
    ("tab.fondos", "Fondos", "Wallpapers"),
    ("tab.sistema", "Sistema", "System"),
    // Subpestañas de Sistema
    ("sys.configuracion", "Configuración", "Settings"),
    ("sys.hardware", "Hardware", "Hardware"),
    ("sys.importar", "Importar", "Import"),
    ("sys.ventanas", "Ventanas", "Windows"),
    ("sys.componentes", "Componentes", "Components"),
    ("sys.rotacion", "Rotación", "Rotation"),
    ("sys.widgets", "Widgets", "Widgets"),
    // Subpestañas de Personalizar
    ("cust.colores", "Colores y tema", "Colors & theme"),
    ("cust.ajustes", "Ajustes visuales", "Visual settings"),
    ("cust.titulo", "Ajustes visuales reversibles", "Reversible visual settings"),
    (
        "cust.subtitulo",
        "Se guardan en ~/.config/gea/personalizacion/ y se inyectan siempre antes del bloque de hardware, sin tocar los archivos originales del autor.",
        "Stored under ~/.config/gea/personalizacion/ and always injected before the hardware block, leaving the author's original files untouched.",
    ),
    ("cust.ventanas_efectos", "Ventanas y efectos", "Windows & effects"),
    ("cust.colores_sinc", "Colores sincronizados (compositor / GTK / Kitty)", "Synced colors (compositor / GTK / Kitty)"),
    ("cust.dia_noche", "Alternancia Día / Noche automática", "Automatic Day / Night switching"),
    ("cust.escala_monitor", "Barras, shells y docks (escala y monitor)", "Bars, shells & docks (scale & monitor)"),
    ("cust.guardar_aplicar", "Guardar y aplicar", "Save & apply"),
    ("cust.restablecer", "Restablecer al estilo del autor", "Reset to author style"),
    // Configuración
    ("cfg.uso_diario", "Uso diario", "Daily usage"),
    ("cfg.hw", "Activar capa de hardware protegida al instalar", "Enable protected hardware layer when installing"),
    ("cfg.pausa_juegos", "Pausar cambios si hay un juego abierto", "Pause changes while a game is running"),
    ("cfg.modo_rendimiento", "Modo rendimiento automático al jugar (Hyprland)", "Automatic gaming performance mode (Hyprland)"),
    ("cfg.rollback_seg", "Duración de auto-rollback (segundos)", "Auto-rollback timeout (seconds)"),
    ("cfg.limpiar_cache", "Limpiar caché de miniaturas", "Clear preview cache"),
    ("cfg.esenciales", "Ajustes esenciales de Gea.", "Core Gea settings."),
    ("cfg.clip_expander", "Reconocimiento de imágenes avanzado", "Advanced image recognition"),
    // Acerca de / cabecera
    ("app.titulo", "Gea", "Gea"),
    ("app.subtitulo", "Gestor visual y reversible de escritorios Linux", "Visual and reversible Linux desktop manager"),
    ("app.acerca", "Acerca de Gea", "About Gea"),
    // Biblioteca
    ("lib.titulo", "Mi biblioteca", "My library"),
    ("lib.subtitulo", "Perfiles descargados, guardados del sistema y tus propias creaciones.", "Downloaded profiles, system snapshots, and your own creations."),
    ("lib.buscar", "Buscar en mi biblioteca", "Search my library"),
    ("lib.guardar_actual", "Guardar escritorio actual", "Save current desktop"),
    ("lib.crear_perfil", "Crear perfil", "Create profile"),
    ("lib.buscar_upd", "Buscar actualizaciones", "Check updates"),
    ("lib.actualizar", "Actualizar", "Refresh"),
    ("lib.traducir", "Traducir", "Translate"),
    ("lib.copias", "Copias", "Backups"),
    ("trad.titulo", "Traducir interfaz del tema", "Translate theme UI"),
    ("trad.aplicar_glosario", "Aplicar glosario (con respaldo)", "Apply glossary (with backup)"),
    ("trad.usar_ia", "Traducir resto con IA local", "Translate remaining with local AI"),
    ("trad.sin_textos", "No se encontraron textos pendientes de traducción.", "No untranslated UI strings found."),
    ("vortex.camaleon", "Modo Camaleón", "Chameleon mode"),
    ("vortex.clasico", "Vortex clásico", "Classic Vortex"),
    ("vortex.camaleon_on", "Modo Camaleón activado (paleta del fondo actual).", "Chameleon mode enabled (current wallpaper palette)."),
    ("vortex.camaleon_off", "Tema Vortex Glass restaurado.", "Vortex Glass theme restored."),
    // Catálogo
    ("cat.titulo", "Explorar", "Explore"),
    ("cat.subtitulo", "Catálogo curado y búsqueda pública en GitHub, GitLab, Codeberg, AUR, Flathub y más.", "Curated catalog and public search across GitHub, GitLab, Codeberg, AUR, Flathub and more."),
    ("cat.buscar", "Buscar en plataformas", "Search platforms"),
    ("cat.todos", "Todos", "All"),
    ("cat.escritorios", "Escritorios", "Desktops"),
    ("cat.widgets", "Widgets", "Widgets"),
    ("cat.docks", "Barras/Docks", "Bars/Docks"),
    ("cat.fondos", "Fondos", "Wallpapers"),
    ("cat.temas", "Temas", "Themes"),
    ("cat.iconos", "Iconos", "Icons"),
    ("cat.cursores", "Cursores", "Cursors"),
    ("cat.fuentes", "Fuentes", "Fonts"),
    ("cat.mas_capa", "+ Capa", "+ Layer"),
    ("cat.mas_perfil", "+ Perfil", "+ Profile"),
    ("cat.vista_previa", "Vista previa", "Preview"),
    ("cat.guardar", "Guardar", "Save"),
    ("cat.descargar", "Descargar", "Download"),
    ("cat.aplicar", "Aplicar", "Apply"),
    ("cat.editar", "Editar", "Edit"),
    ("cat.duplicar", "Duplicar", "Duplicate"),
    ("cat.eliminar", "Eliminar", "Delete"),
    // Apariencia (ui_apariencia.rs)
    ("apr.titulo", "Apariencia", "Appearance"),
    (
        "apr.subtitulo",
        "Unifica los colores de Gea y del dock nativo. Vitreus/Iris sigue el fondo o la paleta elegida; Gea puede leer sus colores sin modificar el shell.",
        "Unifies colors for Gea and the native dock. Vitreus/Iris tracks the wallpaper or selected palette; Gea reads its colors without modifying the shell.",
    ),
    ("apr.paleta_titulo", "Paleta de interfaz y botones", "Interface & button palette"),
    ("apr.tema_0", "Automático · Vitreus o GTK", "Automatic · Vitreus or GTK"),
    ("apr.tema_1", "Grafito", "Graphite"),
    ("apr.tema_2", "Claro", "Light"),
    ("apr.tema_3", "Azul noche", "Midnight blue"),
    ("apr.tema_4", "Verde bosque", "Forest green"),
    ("apr.tema_5", "Alto contraste", "High contrast"),
    ("apr.tema_6", "Seguir Vitreus / Iris", "Follow Vitreus / Iris"),
    ("apr.tema_7", "Paleta personalizada", "Custom palette"),
    ("apr.no_vitreus", "Vitreus no detectado; usando la paleta de reserva.", "Vitreus not detected; using fallback palette."),
    ("apr.local", "Paleta local de Gea.", "Local Gea palette."),
    ("apr.generar_titulo", "Generar desde un fondo o dotfile", "Generate from a wallpaper or dotfile"),
    ("apr.generar_hint", "Imagen, palette.plm o #RRGGBB", "Image, palette.plm or #RRGGBB"),
    ("apr.elegir_archivo", "Elegir archivo", "Choose file"),
    ("apr.generar", "Generar", "Generate"),
    (
        "apr.generar_nota",
        "Para un dotfile, elige su paleta de Vitreus o una imagen de su fondo. No se ejecutan los archivos de configuración.",
        "For a dotfile, pick its Vitreus palette or wallpaper image. Configuration files are never executed.",
    ),
    ("apr.guardada", "Apariencia guardada.", "Appearance saved."),
    ("apr.elige_entrada", "Elige un color, una imagen o una paleta.", "Pick a color, image, or palette."),
    ("apr.generando", "Generando colores…", "Generating colors…"),
    ("apr.paleta_guardada", "Paleta personalizada guardada.", "Custom palette saved."),
    ("apr.paleta_error", "No se pudo generar la paleta.", "Could not generate palette."),
    ("apr.dock_titulo", "Dock de Vitreus", "Vitreus dock"),
    (
        "apr.dock_desc",
        "Con Iris activo y un fondo reconocido por Vitreus, el dock sigue los colores de la imagen. El modo Automático o Seguir Vitreus hace que Gea use esa misma paleta. Para compartir una paleta personalizada, expórtala y elígela en Ajustes → Tema → Yours de Vitreus.",
        "With Iris active and a wallpaper recognized by Vitreus, the dock tracks the image colors. Automatic or Follow Vitreus keeps Gea on the same palette. To share a custom palette, export it and select it in Vitreus under Settings → Theme → Yours.",
    ),
    ("apr.exportar", "Exportar paleta para Vitreus", "Export palette for Vitreus"),
    ("apr.exportar_aviso", "Genera una paleta personalizada o elige Seguir Vitreus primero.", "Generate a custom palette or choose Follow Vitreus first."),
    ("apr.exportar_q", "¿Exportar una paleta de colores nueva?", "Export a new color palette?"),
    ("apr.chooser_titulo", "Elegir imagen o paleta del dotfile", "Choose image or dotfile palette"),
    ("apr.elegir", "Elegir", "Choose"),
    ("apr.cancelar", "Cancelar", "Cancel"),
    // Personalizar (ui_personalizar.rs)
    ("cust.gaps_in", "Espacio interior (gaps_in)", "Inner gaps (gaps_in)"),
    ("cust.gaps_out", "Espacio exterior (gaps_out)", "Outer gaps (gaps_out)"),
    ("cust.borde", "Grosor de borde", "Border width"),
    ("cust.redondeo", "Redondeo de esquinas", "Corner rounding"),
    ("cust.op_act", "Opacidad activa", "Active opacity"),
    ("cust.op_inact", "Opacidad inactiva", "Inactive opacity"),
    ("cust.blur", "Desenfoque (blur)", "Blur"),
    ("cust.anim", "Animaciones", "Animations"),
    ("cust.c_fondo", "Fondo (#RRGGBB)", "Background (#RRGGBB)"),
    ("cust.c_texto", "Texto (#RRGGBB)", "Foreground (#RRGGBB)"),
    ("cust.c_acento", "Acento (#RRGGBB)", "Accent (#RRGGBB)"),
    ("cust.c_bact", "Borde activo (opcional)", "Active border (optional)"),
    ("cust.c_binact", "Borde inactivo (opcional)", "Inactive border (optional)"),
    ("cust.dn_activo", "Activar cambio por franja horaria", "Enable schedule-based switching"),
    ("cust.dn_dia", "Inicio del día (hora 0–23)", "Day start (hour 0–23)"),
    ("cust.dn_noche", "Inicio de la noche (hora 0–23)", "Night start (hour 0–23)"),
    ("cust.dn_estilo_dia", "Paleta / estilo de día", "Day palette / style"),
    ("cust.dn_estilo_noche", "Paleta / estilo de noche", "Night palette / style"),
    ("cust.dn_nota", "Si hay un juego abierto, el cambio se pospone automáticamente.", "If a game is running, switching is automatically deferred."),
    ("cust.escala", "Escala preferida", "Preferred scale"),
    ("cust.escala_auto", "Automática", "Automatic"),
    ("cust.monitor", "Monitor preferido", "Preferred monitor"),
    ("cust.mon_auto", "Automático", "Automatic"),
    ("cust.mon_princ", "Principal", "Primary"),
    ("cust.mon_sec", "Secundario", "Secondary"),
    ("cust.mon_custom", "Personalizado", "Custom"),
    ("cust.mon_salida", "Nombre de salida (ej. HDMI-A-1, DP-1)", "Output name (e.g. HDMI-A-1, DP-1)"),
    ("cust.mon_nota", "Estas preferencias se aplican a las capas gestionadas por Gea sin modificar el bloque GEA HARDWARE.", "These preferences apply to Gea-managed layers without modifying the GEA HARDWARE block."),
    ("cust.estado_ini", "Los cambios solo modifican el bloque delimitado de Gea.", "Changes only modify Gea's delimited block."),
    ("cust.estado_colores", "Para sincronizar colores completa fondo, texto y acento (#RRGGBB).", "To sync colors, fill background, foreground, and accent (#RRGGBB)."),
    // Sistema / Configuración (main.rs)
    ("cfg.guardados", "Ajustes guardados.", "Settings saved."),
    ("cfg.avanzado_nota", "Modelos de reconocimiento de imágenes. Cada uno tiene su propia licencia.", "Image recognition models. Each model carries its own license."),
    // Subpáginas de Sistema (main.rs)
    ("sys.rotacion_titulo", "Rotación de escritorios", "Desktop rotation"),
    ("sys.importar_titulo", "Importar dotfiles", "Import dotfiles"),
    ("sys.hardware_titulo", "Hardware local", "Local hardware"),
    // Biblioteca y Catálogo (ui_tienda.rs)
    ("lib.filtro_creaciones", "Mis creaciones", "My creations"),
    ("lib.filtro_descargados", "Descargados", "Downloaded"),
    ("lib.filtro_favoritos", "Favoritos", "Favorites"),
    ("lib.quitar", "Quitar", "Remove"),
    ("lib.revisar", "Revisar", "Review"),
    ("lib.copias_titulo", "Copias de seguridad", "Backups"),
    ("lib.capas_expander", "Capas acoplables (widgets, docks, temas y fondos)", "Dockable layers (widgets, docks, themes & wallpapers)"),
    ("lib.editar_perfil", "Editar perfil", "Edit profile"),
    ("lib.anadir_perfil", "Añadir a perfil", "Add to profile"),
    ("lib.mantener_titulo", "¿Mantener los cambios?", "Keep these changes?"),
    ("lib.mantener_btn", "Mantener cambios", "Keep changes"),
    ("lib.revertir_btn", "Revertir ahora", "Revert now"),
    ("cat.fuentes_btn", "Fuentes e importar catálogo", "Sources & import catalog"),
    ("cat.fuentes_titulo", "Fuentes de la comunidad", "Community sources"),
    ("cat.anterior", "Anterior", "Previous"),
    ("cat.siguiente", "Siguiente", "Next"),
    ("cat.flatpak_titulo", "Revisar instalación Flatpak", "Review Flatpak installation"),
    ("cat.subtitulo_explorar", "Encuentra dotfiles, escritorios, temas y complementos de la comunidad.", "Discover community dotfiles, desktops, themes and add-ons."),
    ("cat.todas_categorias", "Todas las categorías", "All categories"),
    ("cat.filtro_hint", "Buscar por nombre, tema…", "Filter by name, theme…"),
    ("cat.solo_licencia", "Solo licencia declarada", "Declared license only"),
    ("cat.todas_fuentes", "Todas las fuentes", "All sources"),
    ("cat.sin_resultados", "No hay resultados todavía", "No results yet"),
    ("cat.sin_resultados_sub", "Inicia una barrida en esta categoría o cambia los filtros.", "Run a search in this category or adjust filters."),
    ("cat.buscando", "Buscando proyectos en las fuentes seleccionadas…", "Searching selected sources…"),
    ("cat.otras_fuentes", "Otras", "Other"),
    ("cat.ia_local", "IA local", "Local AI"),
    ("pers.tab_colores", "Colores y tema", "Colors & theme"),
    ("pers.tab_visuales", "Ajustes visuales", "Visual tweaks"),
    ("pers.tab_fondos", "Fondos", "Wallpapers"),
    ("pers.tab_docks", "Docks", "Docks"),
    ("wall.titulo", "Fondos y motor animado", "Wallpapers & live engine"),
    ("wall.sub", "Imágenes estáticas con awww/swww, vídeos y GIFs acelerados por GPU con mpvpaper, y escenas de Steam Workshop vía linux-wallpaperengine.", "Static images via awww/swww, GPU-accelerated videos and GIFs via mpvpaper, and Steam Workshop scenes via linux-wallpaperengine."),
    ("wall.motores", "Motores detectados", "Detected engines"),
    ("wall.sin_motores", "Ningún motor encontrado (instala awww o mpvpaper).", "No engine found (install awww or mpvpaper)."),
    ("wall.monitor", "Monitor", "Monitor"),
    ("wall.todos_monitores", "Todos (*)", "All (*)"),
    ("wall.fps", "FPS máx.", "Max FPS"),
    ("wall.silenciar", "Silenciar vídeo", "Mute video"),
    ("wall.bucle", "Reproducir en bucle", "Loop playback"),
    ("wall.auto_pausa", "Auto-pausa en juegos", "Auto-pause in games"),
    ("wall.carpeta_hint", "Añadir carpeta personalizada (/ruta/absoluta)", "Add custom folder (/absolute/path)"),
    ("wall.anadir", "Añadir", "Add"),
    ("wall.recargar", "Recargar", "Refresh"),
    ("wall.detener", "Detener / Restaurar anterior", "Stop / Restore previous"),
    ("wall.aplicar", "Aplicar", "Apply"),
    ("wall.reproducir", "Reproducir", "Play"),
    ("wall.filtro_todos", "Todos", "All"),
    ("wall.filtro_animados", "Animados", "Animated"),
    ("wall.filtro_imagenes", "Imágenes", "Images"),
    ("wall.tipo_video", "Vídeo GPU", "GPU Video"),
    ("wall.tipo_gif", "GIF GPU", "GPU GIF"),
    ("wall.tipo_imagen", "Imagen", "Image"),
    ("wall.tipo_we", "Wallpaper Engine", "Wallpaper Engine"),
    ("wall.vacio", "No se encontraron fondos en las carpetas escaneadas.", "No wallpapers found in scanned folders."),
    ("wall.nota_capas", "Nota: en Vitreus/Pleamar, mpvpaper puede situarse encima de los widgets de capa 0; awww mantiene las imágenes estáticas siempre debajo.", "Note: on Vitreus/Pleamar, mpvpaper may render above layer-0 widgets; awww always keeps static images underneath."),
    ("wall.tab_biblioteca", "Biblioteca", "Library"),
    ("wall.tab_animados", "Animados", "Animated"),
    ("wall.tab_imagenes", "Imágenes", "Images"),
    ("wall.tab_presentacion", "Presentación", "Slideshow"),
    ("wall.tab_efectos", "Efectos", "Effects"),
    ("wall.tab_workshop", "Steam Workshop", "Steam Workshop"),
    ("wall.tab_online", "Online", "Online"),
    ("wall.buscar_hint", "Buscar por nombre o carpeta...", "Search by name or folder..."),
    ("wall.solo_favs", "Solo favoritos", "Favorites only"),
    ("wall.fav_add", "☆ Favorito", "☆ Favorite"),
    ("wall.fav_ok", "★ Favorito", "★ Favorite"),
    ("wall.activo", "Activo", "Active"),
    ("wall.extraer_paleta", "Extraer paleta", "Extract palette"),
    ("wall.carpetas_extra", "Carpetas añadidas", "Added folders"),
    ("wall.quitar", "Quitar", "Remove"),
    ("wall.mandara_btn", "Abrir Mandara Studio", "Open Mandara Studio"),
    ("wall.transicion", "Transición", "Transition"),
    ("wall.transicion_dur", "Duración (ms)", "Duration (ms)"),
    ("wall.ajuste_video", "Ajuste de vídeo", "Video fit"),
    ("wall.ajuste_llenar", "Llenar (recortar)", "Fill (crop)"),
    ("wall.ajuste_ajustar", "Ajustar (completo)", "Fit (whole)"),
    ("wall.ajuste_estirar", "Estirar", "Stretch"),
    ("wall.brillo", "Brillo (mpvpaper)", "Brightness (mpvpaper)"),
    ("wall.contraste", "Contraste (mpvpaper)", "Contrast (mpvpaper)"),
    ("wall.saturacion", "Saturación (mpvpaper)", "Saturation (mpvpaper)"),
    ("wall.guardar_efectos", "Guardar ajustes", "Save settings"),
    ("wall.guardado_ok", "Ajustes de fondos guardados.", "Wallpaper settings saved."),
    ("wall.pres_titulo", "Presentación automática", "Automatic slideshow"),
    ("wall.pres_desc", "Rota tus fondos automáticamente mientras Gea está abierto, respetando la pausa en juegos.", "Automatically rotates your wallpapers while Gea is open, honoring game pause."),
    ("wall.pres_activar", "Activar presentación automática", "Enable automatic slideshow"),
    ("wall.pres_intervalo", "Intervalo (minutos)", "Interval (minutes)"),
    ("wall.pres_aleatorio", "Orden aleatorio", "Shuffle order"),
    ("wall.pres_solo_img", "Solo imágenes (recomendado en Vitreus/Pleamar)", "Images only (recommended on Vitreus/Pleamar)"),
    ("wall.pres_siguiente", "Siguiente ahora", "Next now"),
    ("wall.pres_sin_cand", "No hay fondos que cumplan los filtros de presentación.", "No wallpapers match the slideshow filters."),
    ("wall.workshop_titulo", "Escenas de Steam Workshop (431960)", "Steam Workshop scenes (431960)"),
    ("wall.workshop_ok", "linux-wallpaperengine detectado y listo.", "linux-wallpaperengine detected and ready."),
    ("wall.workshop_falta", "Para reproducir escenas interactivas de Steam Workshop instala linux-wallpaperengine (AUR: linux-wallpaperengine-git).", "To play interactive Steam Workshop scenes install linux-wallpaperengine (AUR: linux-wallpaperengine-git)."),
    ("wall.workshop_vacio", "No se encontraron escenas en ~/.local/share/Steam/steamapps/workshop/content/431960.", "No scenes found in ~/.local/share/Steam/steamapps/workshop/content/431960."),
    ("wall.online_titulo", "Explorar fondos online (Wallhaven SFW)", "Browse online wallpapers (Wallhaven SFW)"),
    ("wall.online_hint", "Ej.: cyberpunk, minimal, anime, space...", "E.g.: cyberpunk, minimal, anime, space..."),
    ("wall.online_buscar", "Buscar", "Search"),
    ("wall.online_descargar", "Descargar y aplicar", "Download & apply"),
    ("wall.online_buscando", "Buscando en Wallhaven...", "Searching Wallhaven..."),
    ("wall.online_vacio", "Pulsa Buscar o elige un tema rápido para explorar fondos en línea.", "Click Search or pick a quick tag to browse online wallpapers."),
    ("wall.online_nota", "Se descargan solo imágenes HTTPS (máx. 30 MB, SFW) en tu carpeta Gea-Online.", "Downloads HTTPS images only (max 30 MB, SFW) into your Gea-Online folder."),
    ("wall.efectos_titulo", "Motor, transiciones y color", "Engine, transitions & color"),
    ("wall.tab_crear", "Crear", "Create"),
    ("wall.coleccion", "Colección", "Collection"),
    ("wall.coleccion_todas", "Todas", "All"),
    ("wall.carpeta_invalida", "Indica una carpeta absoluta existente.", "Enter an existing absolute folder path."),
    ("wall.detectados_fmt", "fondos detectados", "wallpapers detected"),
    ("wall.resultados_online", "resultados online", "online results"),
    ("wall.crear_titulo", "Generador local de fondos PNG", "Local PNG wallpaper generator"),
    ("wall.crear_desc", "Crea fondos originales en Rust puro sin depender de internet ni programas externos. Se guardan en Gea-Creados.", "Create original wallpapers in pure Rust with no internet or external tools. Saved into Gea-Creados."),
    ("wall.crear_estilo", "Estilo", "Style"),
    ("wall.crear_estilo_degradado", "Degradado suave", "Smooth gradient"),
    ("wall.crear_estilo_aurora", "Aurora / malla", "Aurora / mesh"),
    ("wall.crear_estilo_cyberpunk", "Rejilla cyberpunk / neón", "Cyberpunk / neon grid"),
    ("wall.crear_estilo_grano", "Grano minimalista", "Minimal grain"),
    ("wall.crear_resolucion", "Resolución", "Resolution"),
    ("wall.crear_colores", "Colores (#RRGGBB)", "Colors (#RRGGBB)"),
    ("wall.crear_usar_paleta", "Usar paleta actual de Gea", "Use current Gea palette"),
    ("wall.crear_nombre_hint", "Nombre opcional (ej.: aurora-noche)", "Optional name (e.g.: night-aurora)"),
    ("wall.crear_generar", "Generar y guardar", "Generate & save"),
    ("wall.crear_generar_aplicar", "Generar y aplicar", "Generate & apply"),
    ("wall.crear_generando", "Generando fondo PNG…", "Generating PNG wallpaper…"),
    ("wall.crear_guardado", "Fondo creado y guardado en Gea-Creados.", "Wallpaper created and saved to Gea-Creados."),
    ("wall.crear_color_invalido", "Usa colores hexadecimales válidos (#RRGGBB).", "Use valid hex colors (#RRGGBB)."),
    ("pers.dec_btn_ok", "Preferencia de botones de ventana guardada.", "Window buttons preference saved."),
    ("pers.dec_dock_ok", "Preferencia de dock con paleta guardada.", "Themed dock preference saved."),
    ("pers.dec_quitar", "Quitar bloque de decoración", "Remove decoration block"),
    ("pers.dec_quitado", "Bloque gea-decoracion quitado (copia previa guardada).", "gea-decoracion block removed (backup saved)."),
    ("avz.sddm_sin_respaldos", "Todavía no hay respaldos SDDM guardados en Gea.", "No SDDM backups saved in Gea yet."),
    ("ia.consultando", "Consultando servidor local…", "Querying local server…"),
    ("ia.sin_modelos", "No tienes modelos .gguf descargados todavía.", "You have no downloaded .gguf models yet."),
    ("up.repo_anadido", "Repositorio añadido a Mi biblioteca.", "Repository added to My Library."),
    ("up.buscando_op", "Buscando enlace de dotfiles en comentario del autor...", "Looking for dotfiles link in author's comment..."),
    ("up.descargando_paleta", "Descargando captura para extraer paleta...", "Downloading screenshot to extract palette..."),
    ("up.consultando", "Consultando r/unixporn de forma segura...", "Safely querying r/unixporn..."),
    ("main.acerca_de", "Acerca de Gea", "About Gea"),
    ("main.enlace_hint", "Enlace HTTPS o /ruta/local", "HTTPS link or /local/path"),
    ("main.analizar", "Analizar", "Analyze"),
    ("main.cargar_controles", "Cargar / actualizar controles", "Load / refresh controls"),
    ("main.ventana_enviada", "Ventana enviada al monitor seleccionado.", "Window sent to the selected monitor."),
    ("main.solicitud_enviada", "Solicitud enviada. Actualiza la lista para comprobar el resultado.", "Request sent. Refresh the list to check the result."),
    ("main.capturar_perfil", "Capturar perfil actual", "Capture current profile"),
    ("main.recapturar", "Recapturar (sobrescribir)", "Recapture (overwrite)"),
    ("main.sin_config", "No se pudo determinar ~/.config.", "Could not determine ~/.config."),
    ("pers.tab_atajos", "Atajos", "Shortcuts"),
    ("pers.tab_sddm", "Arranque (SDDM)", "Login (SDDM)"),
    ("pers.tab_diversion", "Diversión", "Fun"),
    ("dock.titulo", "Docks y barras · Preajustes", "Docks & bars · Presets"),
    ("dock.estilo_activo", "Estilo activo", "Active style"),
    ("dock.estilo_guardado", "Estilo guardado", "Saved style"),
    ("dock.usar", "Usar este estilo", "Use this style"),
    ("dock.preview", "Vista previa en vivo", "Live preview"),
    ("dock.macos_nom", "Dock flotante estilo macOS", "macOS-style floating dock"),
    ("dock.macos_desc", "Dock inferior centrado, esquinas redondeadas, iconos grandes y ocultación automática opcional.", "Centered bottom dock with rounded corners, large icons and optional auto-hide."),
    ("dock.lateral_nom", "Dock lateral", "Side dock"),
    ("dock.lateral_desc", "Dock vertical compacto pegado al borde izquierdo o derecho para aprovechar toda la altura.", "Compact vertical dock anchored to the left or right edge to maximize height."),
    ("dock.barra_nom", "Barra minimalista", "Minimalist bar"),
    ("dock.barra_desc", "Barra superior fina y limpia con reloj, espacios de trabajo e indicadores esenciales.", "Slim, clean top bar with clock, workspaces and essential indicators."),
    ("dock.islas_nom", "Islas flotantes", "Floating islands"),
    ("dock.islas_desc", "Cápsulas/islas independientes flotantes en lugar de una barra continua de borde a borde.", "Independent floating pills/islands instead of a continuous edge-to-edge bar."),
    ("keys.titulo", "Atajos de teclado · Perfiles", "Keyboard shortcuts · Profiles"),
    ("keys.perfil_activo", "Perfil activo", "Active profile"),
    ("keys.activar", "Activar perfil y previsualizar bloque", "Activate profile & preview block"),
    ("fun.titulo", "Diversión · Ganchos opcionales", "Fun · Optional hooks"),
    ("fun.habilitar", "Activar módulo Diversión (hooks desacoplados)", "Enable Fun module (decoupled hooks)"),
    ("fun.bienvenida", "Pantalla / mensaje de bienvenida aleatorio", "Random welcome message / screen"),
    ("fun.fastfetch", "Ejecutar fastfetch temático al abrir terminal", "Run themed fastfetch when opening terminal"),
    ("fun.imagen", "Imagen/foto aleatoria al iniciar sesión o abrir terminal", "Random image/photo at login or terminal start"),
    ("fun.anime", "Widgets, textos e iconos anime divertidos", "Fun anime widgets, captions and icons"),
    ("fun.dir_hint", "Carpeta absoluta de imágenes (opcional)", "Absolute image folder path (optional)"),
    ("fun.ff_hint", "Estilo fastfetch (clasico, anime, minimal…)", "fastfetch style (classic, anime, minimal…)"),
    ("fun.textos_iconos", "Textos e iconos divertidos en un clic", "One-click fun captions and icons"),
    ("fun.nota", "Los hooks se guardan en diversion.json y nunca modifican archivos del sistema sin tu acción.", "Hooks are saved in diversion.json and never modify system files without your action."),
    ("fun.guardar", "Guardar ajustes de Diversión", "Save Fun settings"),
    ("sddm.titulo", "Inicio de sesión · SDDM", "Login screen · SDDM"),
    ("sddm.nota", "Gea nunca ejecuta sudo en segundo plano. Al elegir un tema se guarda copia previa en $XDG_DATA_HOME/gea/sddm-backups/ y se muestra el comando seguro para aplicarlo o restaurarlo.", "Gea never runs sudo in the background. Picking a theme saves a backup in $XDG_DATA_HOME/gea/sddm-backups/ and shows the safe command to apply or restore it."),
    ("sddm.restaurar", "Preparar restauración del respaldo previo", "Prepare restore from previous backup"),
    ("sddm.locales", "Temas SDDM detectados localmente", "Locally detected SDDM themes"),
    ("sddm.curados", "Estilos SDDM curados (cristal esmerilado, fondos animados, anime/temporada)", "Curated SDDM styles (frosted glass, animated backgrounds, anime/seasonal)"),
    ("sddm.preparar", "Preparar cambio seguro", "Prepare safe switch"),
    ("sddm.abrir_proyecto", "Abrir proyecto", "Open project"),
    ("adv.titulo", "Opciones avanzadas", "Advanced options"),
    ("adv.sub", "Docks, Atajos, Arranque (SDDM) y Diversión ahora tienen pestaña directa en «Personalizar». Aquí quedan los apartados avanzados de sistema.", "Docks, Shortcuts, Login (SDDM) and Fun now have direct tabs in “Customize”. System-level advanced tools stay here."),
    ("adv.expander", "Mostrar herramientas avanzadas (Calendarios, Widgets, Fondos dinámicos y Scripts)", "Show advanced tools (Calendars, Widgets, Dynamic wallpapers & Scripts)"),
    ("adv.abrir_ia", "Abrir IA local / MCP", "Open Local AI / MCP"),
    ("up.titulo_dlg", "r/unixporn · Historial persistente", "r/unixporn · Persistent history"),
    ("up.cabecera", "r/unixporn · Descubrimientos e historial local", "r/unixporn · Discoveries & local history"),
    ("up.auto", "Auto-escaneo", "Auto-scan"),
    ("up.escanear", "Escanear ahora", "Scan now"),
    ("up.leido", "Marcar leído", "Mark read"),
    ("up.limpiar", "Limpiar no fav.", "Clear non-fav"),
    ("up.todo", "Todo el historial", "All history"),
    ("up.nuevos", "Nuevos", "New"),
    ("up.con_dotfiles", "Con dotfiles", "With dotfiles"),
    ("up.favoritos", "Favoritos", "Favorites"),
    ("up.todos_ent", "Todos", "All"),
    ("up.vacio_titulo", "No hay publicaciones que coincidan con este filtro.", "No posts match this filter."),
    ("up.vacio_sub", "Pulsa «Escanear ahora» para consultar el feed público de r/unixporn.", "Click “Scan now” to fetch the public r/unixporn feed."),
    ("up.nuevo", "Nuevo", "New"),
    ("up.dotfiles_ok", "Dotfiles detectados", "Dotfiles found"),
    ("up.solo_insp", "Solo inspiración", "Inspiration only"),
    ("up.guardar_repo", "Guardar repo", "Save repo"),
    ("up.guardado", "Guardado", "Saved"),
    ("up.buscar_op", "Buscar repo (OP)", "Find repo (OP)"),
    ("up.extraer_paleta", "Extraer paleta", "Extract palette"),
    ("up.abrir", "Abrir", "Open"),
    ("ai.titulo_dlg", "IA local · Motores y modelos GGUF", "Local AI · Engines & GGUF models"),
    ("ai.detectando", "Detectando RAM y VRAM local…", "Detecting local RAM and VRAM…"),
    ("ai.filtro_hint", "Filtrar catálogo o buscar .gguf en Hugging Face…", "Filter catalog or search .gguf on Hugging Face…"),
    ("ai.buscar_hf", "Buscar en Hugging Face", "Search Hugging Face"),
    ("ai.motores", "Motores y runtimes locales", "Local engines & runtimes"),
    ("ai.modelos", "Modelos .gguf", ".gguf models"),
    ("ai.consola", "Consola de prueba rápida y ganchos MCP", "Quick test console & MCP hooks"),
    ("ai.prompt_hint", "Escribe una pregunta de prueba para llama-server (:8080) u Ollama (:11434)…", "Type a test prompt for llama-server (:8080) or Ollama (:11434)…"),
    ("ai.probar", "Probar", "Test"),
    ("ai.descargar", "Descargar", "Download"),
    ("ai.pausar", "Pausar", "Pause"),
    ("ai.descargado", "Descargado", "Downloaded"),
    ("ai.reanudar", "Reanudar", "Resume"),
    ("ai.bib_titulo", "IA local · Modelos descargados", "Local AI · Downloaded models"),
    ("ai.explorar", "Explorar IA local", "Explore Local AI"),
    ("ai.refrescar", "Refrescar", "Refresh"),
    ("ai.eliminar", "Eliminar", "Delete"),
    ("ai.lanzadores", "Lanzadores comunitarios", "Community launchers"),
    ("demo.titulo", "Demo en vivo", "Live demo"),
    ("demo.salir", "Salir / Revertir", "Exit / Revert"),
    ("demo.confirmar", "Aplicar definitivamente", "Keep changes"),
    ("demo.extender", "+30 s", "+30 s"),
    ("demo.cerrar", "Cerrar", "Close"),
    ("demo.probar_vivo", "Probar en vivo (30 s)", "Try live (30 s)"),
    ("demo.activa_en", "Vista previa activa en", "Live preview active on"),
    ("demo.quedan", "Quedan", "Remaining"),
    ("demo.antes_volver", "s antes de volver automáticamente a tu configuración anterior.", "s before automatically reverting to your previous setup."),
    ("demo.nota_guardian", "Puedes usar el escritorio normalmente para probar cómo queda. Si se cierra Gea o la sesión falla, el guardián restaura todo (o con: gea panic).", "You can use your desktop normally to inspect how it looks. If Gea closes or the session crashes, the watchdog restores everything (or run: gea panic)."),
    ("demo.saliendo", "Saliendo de la demo y restaurando tu entorno…", "Exiting demo and restoring your setup…"),
    ("demo.extendida", "Tiempo extendido (+30 s).", "Time extended (+30 s)."),
    ("comun.cerrar", "Cerrar", "Close"),
    ("app.pie", "Linux · escritorio personal", "Linux · personal desktop"),
    ("plan.titulo_prefix", "Aplicar", "Apply"),
    ("plan.intro", "Selecciona los componentes que quieras instalar. Todo archivo reemplazado se guarda antes en una copia verificada con SHA-256; no se ejecutarán instaladores ni se pedirá sudo para archivos de usuario.", "Select the components you want to install. Every replaced file is backed up first with SHA-256 verification; no installers will run and sudo is never requested for user files."),
    ("plan.sel_todo", "Seleccionar todo", "Select all"),
    ("plan.desmarcar_todo", "Desmarcar todo", "Unselect all"),
    ("plan.cancelar", "Cancelar", "Cancel"),
    ("plan.aplicar_sel", "Aplicar selección", "Apply selection"),
    ("plan.grupo_rec", "Configuración reconocida", "Recognized configuration"),
    ("plan.grupo_dud", "Otras carpetas y archivos del perfil", "Other profile folders & files"),
    ("plan.nuevo", "nuevo", "new"),
    ("plan.reemplaza", "reemplaza · copia previa", "replaces · backed up"),
    ("plan.sensible", "sensible · revisar", "sensitive · review"),
    ("plan.fuera_sistema", "Fuera del plan (requiere administrador, no se aplica aquí)", "Excluded (requires administrator, not applied here)"),
    ("plan.acepta", "He revisado el origen y acepto que sus ajustes podrían ejecutar comandos al iniciar sesión.", "I have reviewed the source and accept that its settings may run commands on login."),
    ("plan.analizando", "Analizando programas, fuentes y servicios activos…", "Analyzing programs, fonts and active services…"),
    ("plan.sin_conflictos", "Programas, fuentes y servicios sin conflictos.", "No program, font or service conflicts."),
    ("plan.aviso_deps", "Dependencias no detectadas", "Missing dependencies"),
    ("plan.aviso_deps_sel", "Elementos seleccionados con dependencias faltantes", "Selected items with missing dependencies"),
    ("plan.aviso_sensibles", "Carpetas sensibles seleccionadas (inicio de sesión / servicios)", "Sensitive folders selected (autostart / services)"),
    ("plan.aviso_bin", "Faltan programas", "Missing programs"),
    ("plan.aviso_fuentes", "Faltan fuentes", "Missing fonts"),
    ("plan.sugerido", "Sugerido", "Suggested"),
    ("plan.listo_tip", "Listo para aplicar con copia de seguridad SHA-256.", "Ready to apply with SHA-256 backup."),
    ("plan.listo_est", "Listo para aplicar. No se seguirá ningún enlace simbólico ni se reiniciará automáticamente.", "Ready to apply. No symlinks will be followed and no restart is forced."),
    ("plan.no_symlinks", "No se seguirá ningún enlace simbólico.", "No symlinks will be followed."),
    ("plan.preparando", "Preparando copia y activando resguardo…", "Preparing backup and enabling safety guard…"),
];

pub fn tr_para(idioma: Idioma, clave: &'static str) -> &'static str {
    if let Some(t) = textos_comunidad(idioma).and_then(|t| t.get(clave)) {
        return t;
    }
    TEXTOS_UI
        .iter()
        .find(|(k, _, _)| *k == clave)
        .map(|(_, es, en)| match idioma {
            Idioma::Es => *es,
            _ => *en,
        })
        .unwrap_or(clave)
}

pub fn tr(clave: &'static str) -> &'static str {
    tr_para(idioma_interfaz(), clave)
}

#[cfg(test)]
mod pruebas_locale {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn detecta_locale_estandar_aur_cachyos() {
        assert_eq!(idioma_desde_locale("es_ES.UTF-8"), Idioma::Es);
        assert_eq!(idioma_desde_locale("es_MX"), Idioma::Es);
        assert_eq!(idioma_desde_locale("en_US.UTF-8"), Idioma::En);
        assert_eq!(idioma_desde_locale("C"), Idioma::En);
        assert_eq!(idioma_desde_locale("POSIX"), Idioma::En);
        assert_eq!(idioma_desde_locale("fr_FR.UTF-8"), Idioma::En);

        assert_eq!(
            idioma_desde_vars(
                Some("en_US.UTF-8"),
                Some("es_ES.UTF-8"),
                Some("es_ES.UTF-8")
            ),
            Idioma::En
        );
        assert_eq!(
            idioma_desde_vars(None, Some("es_ES.UTF-8"), Some("en_US.UTF-8")),
            Idioma::Es
        );
        assert_eq!(idioma_desde_vars(None, None, None), Idioma::En);
    }

    /// Lo que se comprueba en cada aportación: JSON válido, claves que existen y nada vacío.
    #[test]
    fn traducciones_de_la_comunidad_son_validas() {
        let claves: HashSet<&str> = TEXTOS_UI.iter().map(|(k, _, _)| *k).collect();
        for (i, texto) in COMUNIDAD {
            let t: Textos = serde_json::from_str(texto)
                .unwrap_or_else(|e| panic!("assets/idiomas/{}.json: {e}", i.codigo()));
            for (k, v) in &t {
                assert!(
                    claves.contains(k.as_str()),
                    "{}: clave desconocida {k}",
                    i.codigo()
                );
                assert!(!v.trim().is_empty(), "{}: {k} vacía", i.codigo());
            }
        }
        assert_eq!(tr_para(Idioma::Zh, "tab.fondos"), "壁纸");
        // Lo que aún no está traducido sale en inglés.
        assert_eq!(tr_para(Idioma::Ja, "cfg.esenciales"), "Core Gea settings.");
        assert_eq!(idioma_desde_locale("ur_PK.UTF-8"), Idioma::Ur);
        assert_eq!(idioma_desde_locale("id_ID"), Idioma::Id);
    }

    #[test]
    fn catalogo_ui_sin_claves_vacias_ni_duplicadas() {
        let mut vistas = HashSet::new();
        for (k, es, en) in TEXTOS_UI {
            assert!(!k.trim().is_empty(), "clave vacía");
            assert!(!es.trim().is_empty(), "traducción ES vacía en {k}");
            assert!(!en.trim().is_empty(), "traducción EN vacía en {k}");
            assert!(vistas.insert(*k), "clave duplicada: {k}");
        }
        assert_eq!(tr_para(Idioma::Es, "tab.catalogo"), "Catálogo");
        assert_eq!(tr_para(Idioma::En, "tab.catalogo"), "Catalog");
        assert_eq!(tr_para(Idioma::En, "apr.titulo"), "Appearance");
        assert_eq!(tr_para(Idioma::En, "cust.guardar_aplicar"), "Save & apply");
        assert_eq!(
            tr_para(Idioma::Es, "cust.guardar_aplicar"),
            "Guardar y aplicar"
        );
    }
}
