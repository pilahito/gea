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

/// Idiomas incluidos localmente en el diagnóstico; sin servicios de traducción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Idioma {
    #[default]
    Es,
    En,
    Pt,
    Fr,
}
impl Idioma {
    pub const TODOS: [Self; 4] = [Self::Es, Self::En, Self::Pt, Self::Fr];
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Pt => "pt",
            Self::Fr => "fr",
        }
    }
    pub fn desde(c: &str) -> Option<Self> {
        match c {
            "es" => Some(Self::Es),
            "en" => Some(Self::En),
            "pt" => Some(Self::Pt),
            "fr" => Some(Self::Fr),
            _ => None,
        }
    }
    pub fn elegir<'a>(self, es: &'a str, en: &'a str, pt: &'a str, fr: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::En => en,
            Self::Pt => pt,
            Self::Fr => fr,
        }
    }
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

/// Regla estándar para AUR/CachyOS: `es*` -> español; cualquier otro locale -> inglés.
pub fn idioma_desde_locale(locale: &str) -> Idioma {
    let l = locale.trim().to_ascii_lowercase();
    if l.starts_with("es") {
        Idioma::Es
    } else {
        Idioma::En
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

pub fn es_espanol() -> bool {
    idioma_sistema() == Idioma::Es
}

/// Catálogo embebido de textos principales de la interfaz (clave -> `(es, en)`).
pub const TEXTOS_UI: &[(&str, &str, &str)] = &[
    // Pestañas principales
    ("tab.catalogo", "Catálogo", "Catalog"),
    ("tab.biblioteca", "Biblioteca", "Library"),
    ("tab.personalizar", "Personalizar", "Customize"),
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
    ("lib.copias", "Copias", "Backups"),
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
    ("cat.mas_capa", "+ Capa", "+ Layer"),
    ("cat.mas_perfil", "+ Perfil", "+ Profile"),
    ("cat.vista_previa", "Vista previa", "Preview"),
    ("cat.guardar", "Guardar", "Save"),
    ("cat.descargar", "Descargar", "Download"),
    ("cat.aplicar", "Aplicar", "Apply"),
    ("cat.editar", "Editar", "Edit"),
    ("cat.duplicar", "Duplicar", "Duplicate"),
    ("cat.eliminar", "Eliminar", "Delete"),
];

pub fn tr_para(idioma: Idioma, clave: &'static str) -> &'static str {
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
    tr_para(idioma_sistema(), clave)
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
    }
}
