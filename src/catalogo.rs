//! Catálogo de shells completos de la comunidad (barra, paneles, lanzador, bloqueo…).
//!
//! Las fichas curadas viven en `assets/catalogo.json` (embebido con `include_str!` para modo
//! offline) y pueden refrescarse en `~/.cache/gea/catalogo.json`. Un shell completo no es un tema:
//! trae su propio instalador, paquetes y servicios. Gea no ejecuta `sudo`: solo informa.

use crate::descubrir::Candidato;
use crate::{biblioteca, motor, rutas};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const VERSION_CATALOGO: u32 = 1;
pub const CATALOGO_EMBEBIDO: &str = include_str!("../assets/catalogo.json");

const COMPOSITORES_CONOCIDOS: &[&str] = &[
    "Hyprland",
    "Niri",
    "Sway",
    "Umbriel",
    "KDE Plasma",
    "pleamar-wm",
    "MangoWC",
    "Mango",
    "labwc",
    "Scroll",
    "Miracle WM",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogoArchivo {
    pub version: u32,
    pub entradas: Vec<Shell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shell {
    pub id: String,
    pub nombre: String,
    #[serde(default)]
    pub autor: Option<String>,
    pub repo: String,
    #[serde(default)]
    pub tipo: Option<String>,
    pub motor: String,
    /// Compositores que el proyecto dice soportar. Vacío = cualquiera de Wayland.
    #[serde(default)]
    pub compositores: Vec<String>,
    #[serde(default)]
    pub etiquetas: Vec<String>,
    #[serde(default)]
    pub nota_compatibilidad: Option<String>,
    #[serde(default)]
    pub captura: Option<String>,
    /// Comando oficial de instalación, tal como lo da el proyecto.
    #[serde(default)]
    pub instalar: String,
    /// Modo de prueba o simulación oficial, si existe.
    #[serde(default)]
    pub probar: Option<String>,
    /// Cómo se quita, si el proyecto lo indica.
    #[serde(default)]
    pub quitar: Option<String>,
    /// El instalador pide contraseña (paquetes del sistema).
    #[serde(default)]
    pub pide_contrasena: bool,
    /// Escritorio con instalador propio y piezas compiladas: copiar su repositorio no sirve.
    #[serde(default)]
    pub completo: bool,
    /// Novedades o avisos sobre la versión comprobada. Vacío = sin notas.
    #[serde(default)]
    pub notas: String,
}

fn repo_slug(repo: &str) -> Option<&str> {
    let r = repo.trim().trim_end_matches('/');
    let slug = if let Some(rest) = r.strip_prefix("https://github.com/") {
        rest
    } else if r.contains("://") {
        return None;
    } else {
        r
    };
    let (a, b) = slug.split_once('/')?;
    if a.is_empty() || b.is_empty() || slug.contains("..") {
        return None;
    }
    Some(slug)
}

fn normalizar_compositor(nombre: &str) -> String {
    let l = nombre.trim().to_ascii_lowercase();
    match l.as_str() {
        "kde" | "plasma" | "kde-plasma" | "kde plasma" => "kde-plasma".into(),
        otro => otro.replace(' ', "-"),
    }
}

/// Ruta de caché refrescable del catálogo (`$XDG_CACHE_HOME/gea/catalogo.json`).
pub fn ruta_cache() -> PathBuf {
    rutas::dir_cache().join("catalogo.json")
}

/// Parsea y valida un documento JSON de catálogo v1.
pub fn parsear_catalogo(json: &str) -> Result<Vec<Shell>, String> {
    let archivo: CatalogoArchivo =
        serde_json::from_str(json).map_err(|e| format!("catálogo JSON inválido: {e}"))?;
    if archivo.version != VERSION_CATALOGO {
        return Err(format!(
            "versión de catálogo no soportada: {}",
            archivo.version
        ));
    }
    if archivo.entradas.is_empty() {
        return Err("catálogo vacío".into());
    }
    let mut vistos = HashSet::new();
    for s in &archivo.entradas {
        if s.id.trim().is_empty() || s.nombre.trim().is_empty() {
            return Err("entrada de catálogo sin id o nombre".into());
        }
        if !vistos.insert(s.id.as_str()) {
            return Err(format!("id repetido en catálogo: {}", s.id));
        }
        if repo_slug(&s.repo).is_none() {
            return Err(format!("repositorio inválido en catálogo: {}", s.repo));
        }
    }
    Ok(archivo.entradas)
}

/// Carga siempre el catálogo embebido (`assets/catalogo.json`), garantizando modo offline.
pub fn cargar_embebido() -> Vec<Shell> {
    parsear_catalogo(CATALOGO_EMBEBIDO).unwrap_or_default()
}

/// Carga desde la caché si existe, no es symlink y es válida; en caso contrario usa el embebido.
pub fn cargar_con_cache(ruta: &Path) -> Vec<Shell> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file()) {
        if let Ok(texto) = fs::read_to_string(ruta) {
            if let Ok(entradas) = parsear_catalogo(&texto) {
                return entradas;
            }
        }
    }
    cargar_embebido()
}

/// Carga el catálogo activo (caché válida o embebido offline).
pub fn cargar() -> Vec<Shell> {
    cargar_con_cache(&ruta_cache())
}

/// Valida y guarda de forma atómica un catálogo refrescado en la ruta de caché indicada.
pub fn guardar_cache(ruta: &Path, json: &str) -> Result<Vec<Shell>, String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("la caché de catálogo no puede ser un enlace simbólico".into());
    }
    let entradas = parsear_catalogo(json)?;
    let archivo = CatalogoArchivo {
        version: VERSION_CATALOGO,
        entradas: entradas.clone(),
    };
    biblioteca::guardar_json(ruta, &archivo)?;
    Ok(entradas)
}

/// Unifica una ficha curada con el mismo modelo `Candidato` de las búsquedas públicas.
pub fn a_candidato(s: &Shell) -> Candidato {
    let comp = if s.compositores.is_empty() {
        "Wayland".to_string()
    } else {
        s.compositores.join(", ")
    };
    let nota = s
        .nota_compatibilidad
        .as_deref()
        .filter(|n| !n.trim().is_empty())
        .or_else(|| (!s.notas.trim().is_empty()).then_some(s.notas.as_str()));
    let es = crate::idioma::es_espanol();
    let descripcion = match nota {
        Some(n) if es => format!("Shell completo ({}) · Compositores: {comp} · {n}", s.motor),
        Some(n) => format!("Full shell ({}) · Compositors: {comp} · {n}", s.motor),
        None if es => format!("Shell completo ({}) · Compositores: {comp}", s.motor),
        None => format!("Full shell ({}) · Compositors: {comp}", s.motor),
    };
    let slug = repo_slug(&s.repo).unwrap_or(s.repo.as_str());
    let url = if s.repo.starts_with("https://") {
        s.repo.clone()
    } else {
        format!("https://github.com/{slug}")
    };
    Candidato {
        id: slug.replace('/', "-").to_lowercase(),
        nombre_completo: slug.to_string(),
        url,
        descripcion,
        estrellas: 0,
        licencia: None,
        preview_url: s.captura.clone(),
    }
}

/// Detecta el compositor a partir de un valor de `XDG_CURRENT_DESKTOP`.
pub fn detectar_compositor_por_xdg(escritorio: &str) -> Option<&'static str> {
    if escritorio
        .split(':')
        .any(|e| e.eq_ignore_ascii_case("KDE") || e.eq_ignore_ascii_case("plasma"))
    {
        return Some("KDE Plasma");
    }
    COMPOSITORES_CONOCIDOS
        .iter()
        .find(|c| escritorio.split(':').any(|e| e.eq_ignore_ascii_case(c)))
        .copied()
}

/// Compositor en el que corre la sesión, por las variables que cada uno deja.
pub fn compositor_actual() -> Option<&'static str> {
    let hay = |v: &str| std::env::var_os(v).is_some_and(|x| !x.is_empty());
    if hay("HYPRLAND_INSTANCE_SIGNATURE") {
        return Some("Hyprland");
    }
    if hay("NIRI_SOCKET") {
        return Some("Niri");
    }
    if hay("SWAYSOCK") {
        return Some("Sway");
    }
    let escritorio = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    detectar_compositor_por_xdg(&escritorio)
}

/// ¿Funciona este shell en ese compositor? Sin compositor conocido, se muestra todo.
pub fn compatible(s: &Shell, compositor: Option<&str>) -> bool {
    match compositor {
        None => true,
        Some(c) => {
            let buscado = normalizar_compositor(c);
            s.compositores.is_empty()
                || s.compositores
                    .iter()
                    .any(|x| normalizar_compositor(x) == buscado)
        }
    }
}

pub fn buscar(entradas: &[Shell], id: &str) -> Option<Shell> {
    entradas.iter().find(|s| s.id == id).cloned()
}

/// Ficha de un escritorio completo a partir de la dirección de su repositorio.
pub fn completo_de_url(entradas: &[Shell], url: &str) -> Option<Shell> {
    let pedido = repo_slug(url)?.trim_end_matches(".git").to_lowercase();
    entradas
        .iter()
        .find(|s| s.completo && repo_slug(&s.repo).is_some_and(|r| r.to_lowercase() == pedido))
        .cloned()
}

/// ¿Está instalado el motor que necesita?
pub fn motor_listo(s: &Shell) -> bool {
    motor::motor_instalado(&s.motor)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_los_escritorios_completos() {
        let c = parsear_catalogo(CATALOGO_EMBEBIDO).unwrap();
        let r = completo_de_url(&c, "https://github.com/ryoku-dev/Ryoku/").unwrap();
        assert!(r.probar.unwrap().ends_with("--dry-run"));
        assert!(completo_de_url(&c, "https://github.com/natepayn3/Vitreus").is_none());
        assert!(completo_de_url(&c, "https://example.org/x").is_none());
    }

    #[test]
    fn catalogo_embebido_es_valido_y_contiene_ryoku() {
        let shells = cargar_embebido();
        assert!(shells.len() >= 6);
        assert!(shells.iter().any(|s| s.id == "ryoku"));
        assert!(shells.iter().any(|s| s.id == "vitreus"));
    }

    #[test]
    fn cada_shell_usa_un_motor_que_gea_conoce() {
        for s in cargar_embebido() {
            assert!(
                motor::MOTORES.iter().any(|m| m.nombre == s.motor),
                "{} usa un motor desconocido: {}",
                s.id,
                s.motor
            );
        }
    }

    #[test]
    fn los_ids_no_se_repiten() {
        let shells = cargar_embebido();
        for (i, s) in shells.iter().enumerate() {
            assert!(
                shells[i + 1..].iter().all(|o| o.id != s.id),
                "id repetido: {}",
                s.id
            );
        }
    }

    #[test]
    fn filtra_por_compositor() {
        let shells = cargar_embebido();
        let en_sway: Vec<_> = shells
            .iter()
            .filter(|s| compatible(s, Some("Sway")))
            .map(|s| s.id.as_str())
            .collect();
        assert!(en_sway.contains(&"dms") && en_sway.contains(&"serpantinum"));
        assert!(!en_sway.contains(&"end4") && !en_sway.contains(&"caelestia"));
        assert_eq!(
            shells.iter().filter(|s| compatible(s, None)).count(),
            shells.len()
        );
        let en_umbriel: Vec<_> = shells
            .iter()
            .filter(|s| compatible(s, Some("Umbriel")))
            .map(|s| s.id.as_str())
            .collect();
        assert!(
            en_umbriel.contains(&"vitreus")
                && en_umbriel.contains(&"serpantinum")
                && en_umbriel.contains(&"ryoku")
        );
    }

    #[test]
    fn cache_valida_sobrescribe_y_corrupta_cae_al_embebido() {
        let base = std::env::temp_dir().join(format!("gea-cat-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let cache = base.join("catalogo.json");

        // Sin caché -> embebido.
        assert_eq!(cargar_con_cache(&cache).len(), cargar_embebido().len());

        // Caché corrupta -> fallback seguro al embebido.
        fs::write(&cache, "{corrupto").unwrap();
        assert_eq!(cargar_con_cache(&cache).len(), cargar_embebido().len());

        // Caché válida v1 -> se utiliza.
        let nuevo = r#"{
            "version": 1,
            "entradas": [{
                "id": "demo",
                "nombre": "Demo Shell",
                "repo": "ejemplo/demo-shell",
                "motor": "Quickshell",
                "compositores": ["Hyprland"],
                "instalar": "echo demo"
            }]
        }"#;
        guardar_cache(&cache, nuevo).unwrap();
        let cargadas = cargar_con_cache(&cache);
        assert_eq!(cargadas.len(), 1);
        assert_eq!(cargadas[0].id, "demo");

        // Convierte a Candidato unificado.
        let c = a_candidato(&cargadas[0]);
        assert_eq!(c.id, "ejemplo-demo-shell");
        assert_eq!(c.url, "https://github.com/ejemplo/demo-shell");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn rechaza_id_repetido_y_version_invalida() {
        assert!(parsear_catalogo(r#"{"version":99,"entradas":[]}"#).is_err());
        let dup = r#"{
            "version": 1,
            "entradas": [
                {"id":"a","nombre":"A","repo":"x/a","motor":"Quickshell","instalar":"echo"},
                {"id":"a","nombre":"A2","repo":"x/a2","motor":"Quickshell","instalar":"echo"}
            ]
        }"#;
        assert!(parsear_catalogo(dup).is_err());
    }

    #[test]
    fn caparazon_shell_y_deteccion_kde_plasma() {
        let shells = cargar_embebido();
        let cap = buscar(&shells, "caparazon-shell").expect("falta caparazon-shell");
        assert_eq!(cap.nombre, "Caparazón Shell");
        assert_eq!(cap.autor.as_deref(), Some("ezku100"));
        assert_eq!(cap.tipo.as_deref(), Some("shell"));
        assert!(cap.captura.is_none());
        assert!(cap
            .nota_compatibilidad
            .as_deref()
            .is_some_and(|n| n.contains("KDE Plasma 6.7+")));
        assert!(compatible(&cap, Some("KDE Plasma")));
        assert!(compatible(&cap, Some("kde-plasma")));
        assert!(compatible(&cap, Some("Niri")));
        assert!(!compatible(&cap, Some("Hyprland")));
        assert_eq!(detectar_compositor_por_xdg("KDE"), Some("KDE Plasma"));
        assert_eq!(
            detectar_compositor_por_xdg("ubuntu:plasma"),
            Some("KDE Plasma")
        );
        let cand = a_candidato(&cap);
        assert_eq!(cand.url, "https://github.com/ezku100/caparazon-shell");
        assert_eq!(cand.nombre_completo, "ezku100/caparazon-shell");
        assert!(cand.preview_url.is_none());
    }
}
