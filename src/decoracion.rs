//! Botones de ventana (− □ ✕) y dock con los colores del dotfiles.
//!
//! Regla: si el dotfiles NO trae botones de ventana o dock, Gea los crea con la paleta de ese
//! dotfiles (si no se le puede sacar paleta, con la azul de Gea). Si ya los trae, no se integra
//! nada. Cada pieza se puede desactivar en Configuración (`Ajustes`).
//!
//! Alcance honesto:
//! - Los botones solo se generan para Hyprland, con `hyprland.lua` (API de Lua) o con
//!   `hyprland.conf` clásico (sintaxis de hyprbars comprobada en su README). Sway, i3 y Niri no
//!   llevan plugin de botones: ahí no se crea nada. El dock (`gea-dock`) funciona en cualquier
//!   compositor con layer-shell.
//! - Necesitan el plugin hyprbars. Gea no lo instala (no usa sudo): solo avisa del comando.
//! - La detección de «ya lo trae» y la extracción de paleta son heurísticas sobre el texto del
//!   repositorio; no están probadas con dotfiles reales.

use crate::biblioteca;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MARCA_INICIO: &str = "-- >>> gea-decoracion (la añade Gea; se quita desde Configuración)";
pub const MARCA_FIN: &str = "-- <<< gea-decoracion";
pub const MARCA_INICIO_CONF: &str =
    "# >>> gea-decoracion (la añade Gea; se quita desde Configuración)";
pub const MARCA_FIN_CONF: &str = "# <<< gea-decoracion";

const MAX_ARCHIVOS: usize = 600;
const MAX_BYTES: u64 = 256 * 1024;
const PROFUNDIDAD: usize = 6;
const OMITIR_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "screenshots",
    "assets",
    "preview",
    "docs",
];
const EXTENSIONES: &[&str] = &[
    "conf", "css", "scss", "toml", "lua", "rasi", "yaml", "yml", "json", "kdl", "ini", "qml", "sh",
];
/// Apps que ya traen su barra: con hyprbars se les quita la suya (la clave de la regla en Lua
/// NO está verificada en pantalla; ver el comentario que se escribe en el archivo generado).
const SIN_BARRA: &[&str] = &["io\\.pilahito\\.Gea"];

// ---------- ajustes ----------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub botones: bool,
    pub dock: bool,
    /// Conservar idioma, teclado, monitores y ajustes propios al aplicar un tema.
    pub personales: bool,
    /// Mostrar la carpeta Escritorio sobre el fondo.
    pub iconos_escritorio: bool,
    /// Hueco por encima de los iconos, para no tapar los widgets del tema.
    pub iconos_margen: u32,
    /// El dock se esconde y sale al llevar el ratón al borde: así no tapa las ventanas.
    pub dock_esconder: bool,
    /// Poner el fondo de pantalla del tema cuando lo trae.
    pub fondo_del_tema: bool,
    /// La tecla Impr hace siempre la captura de Gea.
    pub captura: bool,
    /// SUPER+W y SUPER+coma abren el panel de fondos y estilo de Gea.
    pub panel: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            botones: true,
            dock: true,
            personales: true,
            iconos_escritorio: false,
            iconos_margen: 16,
            dock_esconder: true,
            fondo_del_tema: true,
            captura: true,
            panel: true,
        }
    }
}

pub fn ruta_ajustes() -> PathBuf {
    crate::rutas::dir_config().join("decoracion.json")
}

/// Si no hay archivo o está dañado, vale lo de por defecto (todo activado).
pub fn cargar_ajustes(ruta: &Path) -> Ajustes {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Ajustes::default();
    }
    let legado = biblioteca::ruta_datos().with_file_name("decoracion.json");
    crate::rutas::leer_con_fallback(ruta, &legado)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_ajustes(ruta: &Path, a: &Ajustes) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("decoracion.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(ruta, a)
}

// ---------- paleta ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Paleta {
    pub fondo: String,
    pub panel: String,
    pub acento: String,
    pub texto: String,
}

impl Paleta {
    /// Paleta azul de Gea, para dotfiles sin colores que se puedan leer.
    pub fn gea() -> Paleta {
        Paleta {
            fondo: "#0b1020".into(),
            panel: "#111a2e".into(),
            acento: "#7aa2f7".into(),
            texto: "#e6edf7".into(),
        }
    }
}

impl Paleta {
    /// Desde la paleta general de Gea (la que se extrae de una imagen).
    pub fn desde_general(p: &crate::paleta::Paleta) -> Option<Paleta> {
        Some(Paleta {
            fondo: p.tint.hex(),
            panel: p.panel.hex(),
            acento: p.mint.hex(),
            texto: p.ink.hex(),
        })
    }
}

/// Primer color `#rrggbb`, `rgb(rrggbb)` o `rgba(rrggbbaa)` de una línea, en minúsculas.
fn color_de(linea: &str) -> Option<String> {
    let l = linea.to_ascii_lowercase();
    let b = l.as_bytes();
    let es_hex = |s: &[u8]| s.iter().all(|c| c.is_ascii_hexdigit());
    for (i, &c) in b.iter().enumerate() {
        if c == b'#' && b.len() >= i + 7 && es_hex(&b[i + 1..i + 7]) {
            return Some(format!("#{}", &l[i + 1..i + 7]));
        }
        if c == b'(' && i >= 3 {
            let antes = &l[..i];
            if (antes.ends_with("rgb") || antes.ends_with("rgba"))
                && b.len() >= i + 7
                && es_hex(&b[i + 1..i + 7])
            {
                return Some(format!("#{}", &l[i + 1..i + 7]));
            }
        }
    }
    None
}

/// Nombre de la variable al principio de la línea (`$bg = …`, `background #…`,
/// `@define-color accent #…`, `--bg: …`, `let mint = …`).
fn clave_de(linea: &str) -> Option<String> {
    let mut t = linea.trim().trim_start_matches(|c| "$@-*;/ \t".contains(c));
    for pref in ["define-color ", "let ", "readonly ", "property ", "color "] {
        if let Some(r) = t.strip_prefix(pref) {
            t = r.trim_start();
        }
    }
    let fin = t
        .find(|c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c)))
        .unwrap_or(t.len());
    (fin > 0).then(|| t[..fin].to_ascii_lowercase())
}

const FONDO: &[&str] = &["background", "bg", "base", "background_color"];
const PANEL: &[&str] = &[
    "surface", "panel", "mantle", "crust", "surface0", "color0", "bg_alt", "bg1",
];
const ACENTO: &[&str] = &[
    "accent",
    "primary",
    "color4",
    "blue",
    "mint",
    "active_border",
    "col.active_border",
];
const TEXTO: &[&str] = &["foreground", "fg", "text", "on_surface", "ink"];

fn prioridad(lista: &[&str], clave: &str) -> Option<usize> {
    lista.iter().position(|k| *k == clave)
}

fn es_oscuro(hex: &str) -> bool {
    let n = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f32;
    0.2126 * n(1) + 0.7152 * n(3) + 0.0722 * n(5) < 128.0
}

/// Recorre los archivos de texto de configuración del repositorio.
fn archivos(raiz: &Path) -> Vec<PathBuf> {
    fn visitar(d: &Path, nivel: usize, salida: &mut Vec<PathBuf>) {
        if nivel > PROFUNDIDAD || salida.len() >= MAX_ARCHIVOS {
            return;
        }
        let Ok(rd) = fs::read_dir(d) else { return };
        let mut v: Vec<_> = rd.filter_map(Result::ok).collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let Ok(t) = e.file_type() else { continue };
            if t.is_symlink() {
                continue; // podrían apuntar fuera del repositorio
            }
            let p = e.path();
            if t.is_dir() {
                let n = e.file_name().to_string_lossy().to_string();
                if !OMITIR_DIRS.contains(&n.as_str()) {
                    visitar(&p, nivel + 1, salida);
                }
            } else if t.is_file() {
                salida.push(p);
            }
        }
    }
    let mut v = Vec::new();
    visitar(raiz, 0, &mut v);
    v
}

fn texto_de(p: &Path) -> Option<String> {
    let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
    if !EXTENSIONES.contains(&ext.as_str()) || fs::metadata(p).ok()?.len() > MAX_BYTES {
        return None;
    }
    fs::read_to_string(p).ok()
}

/// Paleta leída de los archivos del dotfiles. `None` si no se encuentra fondo y acento.
pub fn extraer_paleta(repo: &Path) -> Option<Paleta> {
    // (rol, prioridad, color); gana la menor prioridad y, a igualdad, la primera encontrada.
    let mut mejor: [Option<(usize, String)>; 4] = [None, None, None, None];
    for p in archivos(repo) {
        let Some(t) = texto_de(&p) else { continue };
        for linea in t.lines() {
            let (Some(k), Some(c)) = (clave_de(linea), color_de(linea)) else {
                continue;
            };
            for (rol, lista) in [FONDO, PANEL, ACENTO, TEXTO].iter().enumerate() {
                if let Some(pr) = prioridad(lista, &k) {
                    if mejor[rol].as_ref().is_none_or(|(a, _)| pr < *a) {
                        mejor[rol] = Some((pr, c.clone()));
                    }
                }
            }
        }
    }
    let [fondo, panel, acento, texto] = mejor.map(|o| o.map(|(_, c)| c));
    let (fondo, acento) = (fondo?, acento?);
    let texto = texto.unwrap_or_else(|| {
        if es_oscuro(&fondo) {
            "#e6e6e6".into()
        } else {
            "#1a1a1a".into()
        }
    });
    Some(Paleta {
        panel: panel.unwrap_or_else(|| fondo.clone()),
        fondo,
        acento,
        texto,
    })
}

// ---------- ¿ya lo trae el dotfiles? ----------

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Propios {
    pub botones: bool,
    pub dock: bool,
}

fn nombre_de_dock(nombre: &str) -> bool {
    let n = nombre.to_ascii_lowercase();
    let stem = n.split('.').next().unwrap_or("");
    if stem.starts_with("docker") {
        return false;
    }
    stem == "dock"
        || stem.starts_with("dock-")
        || stem.starts_with("dock_")
        || stem.ends_with("dock")
        || stem == "plank"
}

/// Busca señales de que el dotfiles ya trae botones de ventana (hyprbars) o dock.
pub fn detectar_propios(repo: &Path) -> Propios {
    let mut r = Propios::default();
    for p in archivos(repo) {
        if let Some(n) = p.file_name().map(|n| n.to_string_lossy().to_string()) {
            if nombre_de_dock(&n) {
                r.dock = true;
            }
        }
        // Carpetas intermedias con nombre de dock (p. ej. .config/nwg-dock-hyprland/…).
        if p.strip_prefix(repo).ok().is_some_and(|rel| {
            rel.components().any(|c| {
                let s = c.as_os_str().to_string_lossy().to_ascii_lowercase();
                s.contains("nwg-dock") || s == "plank" || s.contains("cairo-dock") || (s == "dock")
            })
        }) {
            r.dock = true;
        }
        if let Some(t) = texto_de(&p) {
            let t = t.to_ascii_lowercase();
            if t.contains("hyprbars") {
                r.botones = true;
            }
            if t.contains("nwg-dock") || t.contains("cairo-dock") {
                r.dock = true;
            }
        }
        if r.botones && r.dock {
            break;
        }
    }
    r
}

// ---------- plan ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motivo {
    Desactivado,
    YaLoTrae,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Accion {
    Crear,
    Omitir(Motivo),
}

impl Accion {
    pub fn texto(&self, que: &str) -> String {
        match self {
            Accion::Crear => format!("{que}: se crea con los colores del dotfiles"),
            Accion::Omitir(Motivo::Desactivado) => format!("{que}: desactivado en Configuración"),
            Accion::Omitir(Motivo::YaLoTrae) => {
                format!("{que}: el dotfiles ya lo trae, no se integra")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decoracion {
    pub botones: Accion,
    pub dock: Accion,
    pub paleta: Paleta,
    /// false = no se pudo leer la paleta del dotfiles y se usa la azul de Gea.
    pub paleta_del_dotfiles: bool,
}

fn decidir(activo: bool, ya_lo_trae: bool) -> Accion {
    if !activo {
        Accion::Omitir(Motivo::Desactivado)
    } else if ya_lo_trae {
        Accion::Omitir(Motivo::YaLoTrae)
    } else {
        Accion::Crear
    }
}

pub fn planificar(repo: &Path, ajustes: &Ajustes) -> Decoracion {
    let propios = detectar_propios(repo);
    let extraida = extraer_paleta(repo);
    Decoracion {
        botones: decidir(ajustes.botones, propios.botones),
        dock: decidir(ajustes.dock, propios.dock),
        paleta_del_dotfiles: extraida.is_some(),
        paleta: extraida.unwrap_or_else(Paleta::gea),
    }
}

// ---------- archivos generados ----------

fn rgb(hex: &str) -> String {
    format!("rgb({})", hex.trim_start_matches('#'))
}

pub fn lua_botones(p: &Paleta) -> String {
    let boton = |icono: &str, fg: &str, accion: &str| {
        format!(
            "    hl.plugin.hyprbars.add_button({{\n        bg_color = \"{}\",\n        fg_color = \"{}\",\n        size = 18,\n        icon = \"{icono}\",\n        action = [[{accion}]],\n    }})\n",
            rgb(&p.panel),
            fg
        )
    };
    let mut s = String::from(
        "-- Generado por Gea con los colores del dotfiles. No lo edites: se vuelve a crear.\n\
         -- Necesita el plugin hyprbars; si no está cargado, este archivo no hace nada.\n\
         if hl.plugin and hl.plugin.hyprbars then\n",
    );
    s.push_str(&format!(
        "    hl.config({{ plugin = {{ hyprbars = {{\n        bar_height = 24,\n        bar_color = \"{}\",\n        bar_title_enabled = false,\n        bar_buttons_alignment = \"right\",\n        bar_button_padding = 6,\n        col = {{ text = \"{}\" }},\n    }} }} }})\n",
        rgb(&p.fondo),
        rgb(&p.texto)
    ));
    // El primer botón añadido queda más a la derecha: cerrar, maximizar, minimizar.
    s.push_str(&boton(
        "✕",
        "rgb(e06c75)",
        "hyprctl dispatch \"hl.dsp.window.close()\"",
    ));
    s.push_str(&boton(
        "□",
        &rgb(&p.acento),
        "hyprctl dispatch \"hl.dsp.window.fullscreen({ mode = \\\"maximized\\\", action = \\\"toggle\\\" })\"",
    ));
    s.push_str(&boton(
        "−",
        &rgb(&p.acento),
        "hyprctl eval \"gea_minimizar()\"",
    ));
    let clases = crate::hyprlang::cadena(&format!("^({})$", SIN_BARRA.join("|")));
    s.push_str(&format!(
        "    -- Apps que ya traen su barra.\n    hl.window_rule({{ name = \"gea-sin-barra\", match = {{ class = {clases} }}, [\"hyprbars:no_bar\"] = true }})\n"
    ));
    s.push_str("end\n");
    s
}

/// Mismos botones para `hyprland.conf` (hyprlang). No se puede proteger con un `if`: si el
/// plugin hyprbars no está cargado, Hyprland mostrará un error de configuración.
pub fn conf_botones(p: &Paleta) -> String {
    let mut s = String::from(
        "# Generado por Gea con los colores del dotfiles. No lo edites: se vuelve a crear.\n\
         # Necesita el plugin hyprbars; sin él, Hyprland avisará de opciones desconocidas.\n",
    );
    s.push_str(&format!(
        "plugin {{\n    hyprbars {{\n        bar_height = 24\n        bar_color = {}\n        bar_title_enabled = false\n        bar_buttons_alignment = right\n        bar_button_padding = 6\n        col.text = {}\n",
        rgb(&p.fondo),
        rgb(&p.texto)
    ));
    // Los botones se listan de derecha a izquierda: cerrar, maximizar, minimizar.
    // Campos: fondo, tamaño, icono, acción, color del icono.
    let b = |icono: &str, fg: &str, accion: &str| {
        format!(
            "        hyprbars-button = {}, 18, {icono}, {accion}, {fg}\n",
            rgb(&p.panel)
        )
    };
    s.push_str(&b("✕", "rgb(e06c75)", "hyprctl dispatch killactive"));
    s.push_str(&b("□", &rgb(&p.acento), "hyprctl dispatch fullscreen 1"));
    s.push_str(&b(
        "−",
        &rgb(&p.acento),
        "hyprctl dispatch movetoworkspacesilent special:minimized",
    ));
    s.push_str("    }\n}\n\n");
    s.push_str(&format!(
        "# Apps que ya traen su barra. OJO: el valor de hyprbars:no_bar no está confirmado en la documentación.\nwindowrule {{\n    name = gea-sin-barra\n    match:class = ^({})$\n    hyprbars:no_bar = true\n}}\n",
        SIN_BARRA.join("|")
    ));
    s
}

/// Estilo de nwg-dock-hyprland con los colores del tema.
pub fn css_dock(p: &Paleta) -> String {
    format!(
        "window {{ background: transparent; }}\n\
         #box {{ background: alpha({}, 0.94); border: 1px solid alpha({}, 0.45); border-radius: 18px; padding: 8px 10px; }}\n\
         #active {{ border-bottom: solid 3px; border-color: {}; }}\n\
         button, image {{ background: none; border-style: none; box-shadow: none; color: {}; }}\n\
         button {{ padding: 4px; margin-left: 4px; margin-right: 4px; font-size: 12px; }}\n\
         button:hover {{ background-color: alpha({}, 0.25); border-radius: 12px; }}\n\
         button:focus {{ box-shadow: none; }}\n",
        p.fondo, p.acento, p.acento, p.texto, p.acento
    )
}

/// Icono de rejilla para el lanzador del dock.
pub fn svg_lanzador(acento: &str) -> String {
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"48\"><g fill=\"{acento}\">"
    );
    for y in [8, 20, 32] {
        for x in [8, 20, 32] {
            s.push_str(&format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"8\" height=\"8\" rx=\"2\"/>"
            ));
        }
    }
    s.push_str("</g></svg>\n");
    s
}

// ---------- bloque en hyprland.lua (puro, con pruebas) ----------

pub fn quitar_bloque(texto: &str) -> String {
    quitar_entre(texto, MARCA_INICIO, MARCA_FIN)
}

fn quitar_entre(texto: &str, inicio: &str, fin_marca: &str) -> String {
    let (Some(i), Some(f)) = (texto.find(inicio), texto.find(fin_marca)) else {
        return texto.to_string();
    };
    if f < i {
        return texto.to_string();
    }
    let fin = f + fin_marca.len();
    let fin = if texto[fin..].starts_with('\n') {
        fin + 1
    } else {
        fin
    };
    let mut s = texto[..i].trim_end_matches('\n').to_string();
    s.push('\n');
    s.push_str(&texto[fin..]);
    s
}

/// Igual que `quitar_bloque` y `poner_bloque`, para `hyprland.conf` (comentarios con `#`,
/// y `source` en vez de `dofile`).
pub fn quitar_bloque_conf(texto: &str) -> String {
    quitar_entre(texto, MARCA_INICIO_CONF, MARCA_FIN_CONF)
}

pub fn poner_bloque_conf(texto: &str, conf_generado: &Path) -> Result<String, String> {
    let ruta = conf_generado.to_string_lossy();
    if ruta.contains('\n') {
        return Err("la ruta contiene un salto de línea".into());
    }
    let mut s = quitar_bloque_conf(texto);
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s.push_str(&format!(
        "\n{MARCA_INICIO_CONF}\nsource = {ruta}\n{MARCA_FIN_CONF}\n"
    ));
    Ok(s)
}

/// Añade (o reemplaza) el bloque que carga el archivo generado. Idempotente.
pub fn poner_bloque(texto: &str, lua_generado: &Path) -> Result<String, String> {
    let ruta = lua_generado.to_string_lossy();
    if ruta.contains("]=]") {
        return Err("la ruta contiene ']=]' y no se puede escribir en Lua".into());
    }
    let mut s = quitar_bloque(texto);
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s.push_str(&format!(
        "\n{MARCA_INICIO}\npcall(dofile, [=[{ruta}]=])\n{MARCA_FIN}\n"
    ));
    Ok(s)
}

// ---------- aplicar / quitar ----------

/// Escribe los archivos de lo que haya que crear. `datos` es la carpeta de datos de Gea y
/// `hypr` la carpeta `hypr` ya instalada (con `hyprland.lua` o `hyprland.conf`). Devuelve avisos.
pub fn aplicar(dec: &Decoracion, datos: &Path, hypr: &Path) -> Result<Vec<String>, String> {
    let dir = datos.join("decoracion");
    let mut avisos = Vec::new();
    if !dec.paleta_del_dotfiles {
        avisos.push("No se pudo leer la paleta del dotfiles: se usa la azul de Gea.".to_string());
    }
    if dec.botones == Accion::Crear {
        let lua = hypr.join("hyprland.lua");
        let conf = hypr.join("hyprland.conf");
        if lua.is_file() {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let gen = dir.join("hyprbars.lua");
            fs::write(&gen, lua_botones(&dec.paleta)).map_err(|e| e.to_string())?;
            let actual = fs::read_to_string(&lua).map_err(|e| e.to_string())?;
            fs::write(&lua, poner_bloque(&actual, &gen)?).map_err(|e| e.to_string())?;
            avisos.push(
                "Botones listos (Lua). Necesitan el plugin hyprbars; si no lo tienes, instálalo \
                 tú con hyprpm (Gea no usa sudo)."
                    .into(),
            );
        } else if conf.is_file() {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let gen = dir.join("hyprbars.conf");
            fs::write(&gen, conf_botones(&dec.paleta)).map_err(|e| e.to_string())?;
            let actual = fs::read_to_string(&conf).map_err(|e| e.to_string())?;
            fs::write(&conf, poner_bloque_conf(&actual, &gen)?).map_err(|e| e.to_string())?;
            avisos.push(
                "Botones listos (hyprland.conf). Necesitan el plugin hyprbars cargado; sin él \
                 Hyprland mostrará un error de configuración. Instálalo tú con hyprpm."
                    .into(),
            );
        } else {
            avisos.push(
                "Botones omitidos: no hay hyprland.lua ni hyprland.conf (solo se admite Hyprland)."
                    .into(),
            );
        }
    }
    if dec.dock == Accion::Crear {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("dock.css"), css_dock(&dec.paleta)).map_err(|e| e.to_string())?;
        avisos.push(
            "Colores del dock listos (decoracion/dock.css). El dock es gea-dock, opcional.".into(),
        );
    }
    Ok(avisos)
}

/// Quita los bloques de hyprland.lua / hyprland.conf y los archivos generados.
pub fn quitar(datos: &Path, hypr: &Path) -> Result<(), String> {
    for (nombre, f) in [
        ("hyprland.lua", quitar_bloque as fn(&str) -> String),
        ("hyprland.conf", quitar_bloque_conf as fn(&str) -> String),
    ] {
        let ruta = hypr.join(nombre);
        if let Ok(t) = fs::read_to_string(&ruta) {
            let limpio = f(&t);
            if limpio != t {
                fs::write(&ruta, limpio).map_err(|e| e.to_string())?;
            }
        }
    }
    for f in [
        "gea-capa.lua",
        "gea-personal.lua",
        "gea-dock.sh",
        "gea-paneles.sh",
        "gea-lanzador.sh",
        "gea-iconos.sh",
    ] {
        let _ = fs::remove_file(hypr.join(f));
    }
    let dir = datos.join("decoracion");
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-deco-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn escribir(base: &Path, rel: &str, t: &str) {
        let p = base.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, t).unwrap();
    }

    #[test]
    fn color_y_clave_en_varios_formatos() {
        assert_eq!(color_de("background #282C34;"), Some("#282c34".into()));
        assert_eq!(
            color_de("col.active_border = rgba(62bac6ff)"),
            Some("#62bac6".into())
        );
        assert_eq!(color_de("$bg = rgb(21252B)"), Some("#21252b".into()));
        assert_eq!(color_de("sin color aquí"), None);
        assert_eq!(
            clave_de("@define-color accent #7aa2f7;").as_deref(),
            Some("accent")
        );
        assert_eq!(
            clave_de("    let mint   = #62bac6").as_deref(),
            Some("mint")
        );
        assert_eq!(clave_de("$bg = rgb(21252B)").as_deref(), Some("bg"));
        assert_eq!(clave_de("--bg: #111").as_deref(), Some("bg"));
    }

    #[test]
    fn paleta_se_lee_de_kitty_y_css() {
        let d = tmp("paleta");
        escribir(
            &d,
            ".config/kitty/kitty.conf",
            "foreground #c9ccd3\nbackground #21252b\ncolor4 #62bac6\n",
        );
        let p = extraer_paleta(&d).unwrap();
        assert_eq!(p.fondo, "#21252b");
        assert_eq!(p.acento, "#62bac6");
        assert_eq!(p.texto, "#c9ccd3");
        assert_eq!(p.panel, "#21252b", "sin panel, usa el fondo");
    }

    #[test]
    fn sin_colores_legibles_no_hay_paleta_y_se_usa_la_de_gea() {
        let d = tmp("sinpaleta");
        escribir(&d, ".config/hypr/hyprland.lua", "-- nada de colores\n");
        assert_eq!(extraer_paleta(&d), None);
        let dec = planificar(&d, &Ajustes::default());
        assert!(!dec.paleta_del_dotfiles);
        assert_eq!(dec.paleta, Paleta::gea());
    }

    #[test]
    fn texto_claro_u_oscuro_segun_el_fondo() {
        let d = tmp("contraste");
        escribir(
            &d,
            "a.css",
            "@define-color bg #ffffff;\n@define-color accent #0000ff;\n",
        );
        assert_eq!(extraer_paleta(&d).unwrap().texto, "#1a1a1a");
    }

    #[test]
    fn detecta_lo_que_ya_trae() {
        let d = tmp("propios");
        escribir(
            &d,
            ".config/hypr/hyprland.conf",
            "plugin { hyprbars { bar_height = 20 } }\n",
        );
        escribir(&d, ".config/nwg-dock-hyprland/style.css", "window { }\n");
        assert_eq!(
            detectar_propios(&d),
            Propios {
                botones: true,
                dock: true
            }
        );
        let v = tmp("vacio");
        escribir(
            &v,
            ".config/hypr/hyprland.conf",
            "general { gaps_in = 5 }\n",
        );
        escribir(&v, ".config/docker/config.json", "{}\n");
        assert_eq!(
            detectar_propios(&v),
            Propios::default(),
            "docker no es dock"
        );
        let q = tmp("qml");
        escribir(&q, ".config/quickshell/Dock.qml", "Item {}\n");
        assert!(detectar_propios(&q).dock);
    }

    #[test]
    fn decide_segun_ajuste_y_si_ya_lo_trae() {
        assert_eq!(decidir(true, false), Accion::Crear);
        assert_eq!(decidir(true, true), Accion::Omitir(Motivo::YaLoTrae));
        assert_eq!(decidir(false, false), Accion::Omitir(Motivo::Desactivado));
        assert_eq!(decidir(false, true), Accion::Omitir(Motivo::Desactivado));
    }

    #[test]
    fn ajustes_se_guardan_y_un_archivo_roto_vale_el_defecto() {
        let d = tmp("ajustes");
        let r = d.join("decoracion.json");
        assert_eq!(cargar_ajustes(&r), Ajustes::default());
        guardar_ajustes(
            &r,
            &Ajustes {
                botones: false,
                dock: true,
                personales: true,
                iconos_escritorio: true,
                iconos_margen: 200,
                dock_esconder: false,
                fondo_del_tema: false,
                panel: false,
                captura: false,
            },
        )
        .unwrap();
        assert_eq!(
            cargar_ajustes(&r),
            Ajustes {
                botones: false,
                dock: true,
                personales: true,
                iconos_escritorio: true,
                iconos_margen: 200,
                dock_esconder: false,
                fondo_del_tema: false,
                panel: false,
                captura: false
            }
        );
        fs::write(&r, "no es json").unwrap();
        assert_eq!(cargar_ajustes(&r), Ajustes::default());
    }

    #[test]
    fn el_lua_generado_usa_la_paleta_y_se_protege_sin_plugin() {
        let p = Paleta {
            fondo: "#21252b".into(),
            panel: "#282c34".into(),
            acento: "#62bac6".into(),
            texto: "#c9ccd3".into(),
        };
        let l = lua_botones(&p);
        assert!(
            l.contains("rgb(21252b)")
                && l.contains("rgb(282c34)")
                && l.contains("rgb(62bac6)")
                && l.contains("rgb(c9ccd3)")
        );
        assert!(
            l.starts_with("-- Generado por Gea")
                && l.contains("if hl.plugin and hl.plugin.hyprbars then")
        );
        assert!(
            l.find("✕").unwrap() < l.find("□").unwrap()
                && l.find("□").unwrap() < l.find("−").unwrap()
        );
        assert!(css_dock(&p).contains("#62bac6"));
        assert!(
            l.contains("^(io\\\\.pilahito"),
            "la barra invertida va escapada en Lua"
        );
    }

    #[test]
    fn el_bloque_es_idempotente_y_se_quita_limpio() {
        let original = "hl.config({})\n";
        let ruta = Path::new("/home/x/.local/share/gea/decoracion/hyprbars.lua");
        let una = poner_bloque(original, ruta).unwrap();
        let dos = poner_bloque(&una, ruta).unwrap();
        assert_eq!(una, dos);
        assert_eq!(una.matches(MARCA_INICIO).count(), 1);
        assert_eq!(quitar_bloque(&una), original);
        assert_eq!(quitar_bloque(original), original);
        assert!(poner_bloque(original, Path::new("/a]=]b")).is_err());
    }

    #[test]
    fn aplicar_y_quitar_de_punta_a_punta() {
        let datos = tmp("datos");
        let hypr = datos.join("hypr");
        fs::create_dir_all(&hypr).unwrap();
        let hl = hypr.join("hyprland.lua");
        fs::write(&hl, "hl.config({})\n").unwrap();
        let dec = Decoracion {
            botones: Accion::Crear,
            dock: Accion::Omitir(Motivo::YaLoTrae),
            paleta: Paleta::gea(),
            paleta_del_dotfiles: false,
        };
        let avisos = aplicar(&dec, &datos, &hypr).unwrap();
        assert!(avisos.iter().any(|a| a.contains("azul de Gea")));
        assert!(datos.join("decoracion/hyprbars.lua").is_file());
        assert!(
            !datos.join("decoracion/dock.css").exists(),
            "el dock ya lo trae: no se crea"
        );
        assert!(fs::read_to_string(&hl).unwrap().contains(MARCA_INICIO));
        quitar(&datos, &hypr).unwrap();
        assert_eq!(fs::read_to_string(&hl).unwrap(), "hl.config({})\n");
        assert!(!datos.join("decoracion").exists());
    }

    #[test]
    fn sin_hyprland_lua_no_se_toca_nada() {
        let datos = tmp("sinlua");
        let dec = Decoracion {
            botones: Accion::Crear,
            dock: Accion::Omitir(Motivo::Desactivado),
            paleta: Paleta::gea(),
            paleta_del_dotfiles: true,
        };
        let avisos = aplicar(&dec, &datos, &datos.join("hypr")).unwrap();
        assert!(avisos.iter().any(|a| a.contains("Botones omitidos")));
        assert!(!datos.join("decoracion").exists());
    }

    #[test]
    fn el_conf_clasico_usa_la_sintaxis_de_hyprbars_y_se_aplica_y_quita() {
        let p = Paleta {
            fondo: "#21252b".into(),
            panel: "#282c34".into(),
            acento: "#62bac6".into(),
            texto: "#c9ccd3".into(),
        };
        let c = conf_botones(&p);
        assert!(c.contains("plugin {\n    hyprbars {"));
        assert!(c.contains(
            "hyprbars-button = rgb(282c34), 18, ✕, hyprctl dispatch killactive, rgb(e06c75)"
        ));
        assert!(
            c.find("✕").unwrap() < c.find("□").unwrap()
                && c.find("□").unwrap() < c.find("−").unwrap()
        );
        assert!(c.contains("col.text = rgb(c9ccd3)"));

        let datos = tmp("conf");
        let hypr = datos.join("hypr");
        fs::create_dir_all(&hypr).unwrap();
        let conf = hypr.join("hyprland.conf");
        fs::write(&conf, "general {\n}\n").unwrap();
        let dec = Decoracion {
            botones: Accion::Crear,
            dock: Accion::Omitir(Motivo::Desactivado),
            paleta: p,
            paleta_del_dotfiles: true,
        };
        aplicar(&dec, &datos, &hypr).unwrap();
        let t = fs::read_to_string(&conf).unwrap();
        assert!(t.contains(MARCA_INICIO_CONF) && t.contains("source = "));
        assert_eq!(
            poner_bloque_conf(&t, &datos.join("decoracion/hyprbars.conf"))
                .unwrap()
                .matches(MARCA_INICIO_CONF)
                .count(),
            1
        );
        quitar(&datos, &hypr).unwrap();
        assert_eq!(fs::read_to_string(&conf).unwrap(), "general {\n}\n");
        assert!(!datos.join("decoracion").exists());
    }
}
