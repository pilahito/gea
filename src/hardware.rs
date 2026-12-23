//! Capa de hardware intocable: captura monitores, teclado/input y variables env/GPU
//! en `~/.config/gea/hardware/` y los inyecta en un bloque delimitado idempotente
//! al final del archivo principal del compositor, sin tocar nunca las copias de seguridad.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MARCA_INICIO_CONF: &str = "# >>> GEA HARDWARE START";
pub const MARCA_FIN_CONF: &str = "# <<< GEA HARDWARE END";
pub const MARCA_INICIO_LUA: &str = "-- >>> GEA HARDWARE START";
pub const MARCA_FIN_LUA: &str = "-- <<< GEA HARDWARE END";
pub const MARCA_INICIO_KDL: &str = "// >>> GEA HARDWARE START";
pub const MARCA_FIN_KDL: &str = "// <<< GEA HARDWARE END";

const PREFIJO_DESHABILITADO_CONF: &str = "# [gea-disabled] ";
const PREFIJO_DESHABILITADO_LUA: &str = "-- [gea-disabled] ";
const PREFIJO_DESHABILITADO_KDL: &str = "// [gea-disabled] ";

/// Compositores con adaptador de perfil de hardware.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorHardware {
    HyprlandConf,
    HyprlandLua,
    Sway,
    Niri,
    Otro(String),
}

/// Interfaz extensible para añadir nuevos compositores sin tocar `instalar.rs`.
pub trait AdaptadorHardware {
    fn nombre_perfil(&self) -> &'static str;
    fn ruta_config_principal(&self, config: &Path) -> PathBuf;
    fn marcas(&self) -> (&'static str, &'static str);
    fn extraer(&self, contenido: &str) -> String;
    fn comentar_monitores_ajenos(&self, contenido: &str) -> String;
}

impl AdaptadorHardware for CompositorHardware {
    fn nombre_perfil(&self) -> &'static str {
        match self {
            Self::HyprlandConf => "hyprland.conf",
            Self::HyprlandLua => "hyprland.lua",
            Self::Sway => "sway.conf",
            Self::Niri => "niri.kdl",
            Self::Otro(_) => "hardware.conf",
        }
    }

    fn ruta_config_principal(&self, config: &Path) -> PathBuf {
        match self {
            Self::HyprlandConf => config.join("hypr/hyprland.conf"),
            Self::HyprlandLua => config.join("hypr/hyprland.lua"),
            Self::Sway => config.join("sway/config"),
            Self::Niri => config.join("niri/config.kdl"),
            Self::Otro(nombre) => config.join(nombre).join("config"),
        }
    }

    fn marcas(&self) -> (&'static str, &'static str) {
        match self {
            Self::HyprlandLua => (MARCA_INICIO_LUA, MARCA_FIN_LUA),
            Self::Niri => (MARCA_INICIO_KDL, MARCA_FIN_KDL),
            Self::HyprlandConf | Self::Sway | Self::Otro(_) => (MARCA_INICIO_CONF, MARCA_FIN_CONF),
        }
    }

    fn extraer(&self, contenido: &str) -> String {
        match self {
            Self::HyprlandConf => extraer_hyprland_conf(contenido),
            Self::HyprlandLua => extraer_hyprland_lua(contenido),
            Self::Sway => extraer_sway_conf(contenido),
            Self::Niri => extraer_niri_kdl(contenido),
            Self::Otro(_) => String::new(),
        }
    }

    fn comentar_monitores_ajenos(&self, contenido: &str) -> String {
        match self {
            Self::HyprlandConf => comentar_lineas_hyprland_conf(contenido),
            Self::HyprlandLua => comentar_lineas_hyprland_lua(contenido),
            Self::Sway => comentar_prefijo(contenido, "output ", PREFIJO_DESHABILITADO_CONF),
            Self::Niri => comentar_bloque_niri(contenido),
            Self::Otro(_) => contenido.to_string(),
        }
    }
}

/// Resultado de intentar capturar un perfil de hardware.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoCaptura {
    pub compositor: CompositorHardware,
    pub archivo_perfil: PathBuf,
    pub escrito: bool,
    pub lineas_extraidas: usize,
}

/// Resultado de inyectar un perfil de hardware en una configuración instalada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoInyeccion {
    pub compositor: CompositorHardware,
    pub archivo_destino: PathBuf,
    pub monitores_comentados: usize,
}

/// Ruta por defecto donde se almacenan los perfiles de hardware.
pub fn dir_hardware() -> PathBuf {
    crate::rutas::dir_hardware()
}

fn es_archivo_regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

fn es_dir_real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

fn es_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Detecta qué adaptador de hardware aplica dentro de un directorio `~/.config`.
/// Prioriza `hyprland.lua` sobre `hyprland.conf` si existen ambos, igual que `plataforma.rs`.
pub fn detectar_compositor(config: &Path) -> Option<CompositorHardware> {
    if es_archivo_regular(&config.join("hypr/hyprland.lua")) {
        return Some(CompositorHardware::HyprlandLua);
    }
    if es_archivo_regular(&config.join("hypr/hyprland.conf")) {
        return Some(CompositorHardware::HyprlandConf);
    }
    if es_archivo_regular(&config.join("sway/config")) {
        return Some(CompositorHardware::Sway);
    }
    if es_archivo_regular(&config.join("niri/config.kdl")) {
        return Some(CompositorHardware::Niri);
    }
    None
}

/// Elimina cualquier bloque `GEA HARDWARE START/END` previo antes de analizar o reinyectar.
fn quitar_bloque_hardware(contenido: &str, inicio: &str, fin: &str) -> String {
    let mut salida = Vec::new();
    let mut dentro = false;
    for linea in contenido.lines() {
        let trimmed = linea.trim();
        if trimmed == inicio {
            dentro = true;
            continue;
        }
        if dentro {
            if trimmed == fin {
                dentro = false;
            }
            continue;
        }
        salida.push(linea);
    }
    let mut res = salida.join("\n");
    if contenido.ends_with('\n') && !res.is_empty() {
        res.push('\n');
    }
    res
}

fn delta_llaves(linea: &str) -> i32 {
    let mut d = 0i32;
    let mut en_comillas = None;
    let mut escape = false;
    for ch in linea.chars() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(q) = en_comillas {
            if ch == '\\' {
                escape = true;
            } else if ch == q {
                en_comillas = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => en_comillas = Some(ch),
            '#' => break,
            '{' => d += 1,
            '}' => d -= 1,
            _ => {}
        }
    }
    d
}

fn delta_parentesis(linea: &str) -> i32 {
    let mut d = 0i32;
    let mut en_comillas = None;
    let mut escape = false;
    for ch in linea.chars() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(q) = en_comillas {
            if ch == '\\' {
                escape = true;
            } else if ch == q {
                en_comillas = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => en_comillas = Some(ch),
            '(' => d += 1,
            ')' => d -= 1,
            _ => {}
        }
    }
    d
}

fn es_asignacion_conf(linea_trim: &str, clave: &str) -> bool {
    let Some(resto) = linea_trim.strip_prefix(clave) else {
        return false;
    };
    resto.trim_start().starts_with('=')
}

fn extraer_hyprland_conf(contenido: &str) -> String {
    let limpio = quitar_bloque_hardware(contenido, MARCA_INICIO_CONF, MARCA_FIN_CONF);
    let mut salida = Vec::new();
    let mut prof_input = 0i32;

    for linea in limpio.lines() {
        let trim = linea.trim();
        if prof_input > 0 {
            salida.push(linea);
            prof_input += delta_llaves(linea);
            if prof_input < 0 {
                prof_input = 0;
            }
            continue;
        }
        if trim.is_empty() || trim.starts_with('#') {
            continue;
        }
        if es_asignacion_conf(trim, "monitor")
            || es_asignacion_conf(trim, "env")
            || es_asignacion_conf(trim, "kb_layout")
        {
            salida.push(linea);
            continue;
        }
        if let Some(resto) = trim.strip_prefix("input") {
            let resto = resto.trim_start();
            if resto.starts_with('{') {
                salida.push(linea);
                prof_input = delta_llaves(linea).max(0);
            }
        }
    }
    salida.join("\n")
}

fn es_llamada_lua_hardware(trim: &str) -> bool {
    let es_monitor = trim.starts_with("hl.monitor(") || trim.starts_with("hl.monitor (");
    let es_env = trim.starts_with("hl.env(") || trim.starts_with("hl.env (");
    let es_input = trim.contains("kb_layout")
        || (trim.starts_with("input") && trim.contains('='))
        || (trim.starts_with("hl.config(") && trim.contains("input"));
    es_monitor || es_env || es_input
}

fn extraer_hyprland_lua(contenido: &str) -> String {
    let limpio = quitar_bloque_hardware(contenido, MARCA_INICIO_LUA, MARCA_FIN_LUA);
    let mut salida = Vec::new();
    let mut prof_paren = 0i32;
    let mut prof_llave = 0i32;
    let mut capturando_bloque = false;
    let mut buffer = Vec::new();

    for linea in limpio.lines() {
        let trim = linea.trim();
        if capturando_bloque {
            buffer.push(linea);
            prof_paren += delta_parentesis(linea);
            prof_llave += delta_llaves(linea);
            if prof_paren <= 0 && prof_llave <= 0 {
                salida.append(&mut buffer);
                capturando_bloque = false;
                prof_paren = 0;
                prof_llave = 0;
            }
            continue;
        }
        if trim.is_empty() || trim.starts_with("--") {
            continue;
        }
        if es_llamada_lua_hardware(trim) {
            let dp = delta_parentesis(linea);
            let dl = delta_llaves(linea);
            if dp > 0 || dl > 0 {
                capturando_bloque = true;
                prof_paren = dp;
                prof_llave = dl;
                buffer.push(linea);
            } else {
                salida.push(linea);
            }
            continue;
        }
        if trim.starts_with("hl.config(") || trim.starts_with("hl.config (") {
            let dp = delta_parentesis(linea);
            let dl = delta_llaves(linea);
            if dp > 0 || dl > 0 {
                capturando_bloque = true;
                prof_paren = dp;
                prof_llave = dl;
                buffer.push(linea);
            }
        }
    }
    if !buffer.is_empty() {
        // Solo conservar bloques pendientes si mencionan input/kb_layout/monitor/env.
        let texto = buffer.join("\n");
        if texto.contains("input")
            || texto.contains("kb_layout")
            || texto.contains("hl.monitor")
            || texto.contains("hl.env")
        {
            salida.extend(buffer);
        }
    }
    // Si se capturó un `hl.config({ ... })` entero que no contiene input/kb_layout, filtrarlo.
    let mut filtrado = Vec::new();
    let mut bloque_tmp = Vec::new();
    let mut en_cfg = false;
    let mut dp = 0i32;
    let mut dl = 0i32;
    for linea in salida {
        let trim = linea.trim();
        if !en_cfg && (trim.starts_with("hl.config(") || trim.starts_with("hl.config (")) {
            let p = delta_parentesis(linea);
            let l = delta_llaves(linea);
            if p > 0 || l > 0 {
                en_cfg = true;
                dp = p;
                dl = l;
                bloque_tmp.push(linea);
                continue;
            }
            if linea.contains("input") || linea.contains("kb_layout") {
                filtrado.push(linea);
            }
            continue;
        }
        if en_cfg {
            bloque_tmp.push(linea);
            dp += delta_parentesis(linea);
            dl += delta_llaves(linea);
            if dp <= 0 && dl <= 0 {
                let unido = bloque_tmp.join("\n");
                if unido.contains("input") || unido.contains("kb_layout") {
                    filtrado.append(&mut bloque_tmp);
                } else {
                    bloque_tmp.clear();
                }
                en_cfg = false;
            }
        } else {
            filtrado.push(linea);
        }
    }
    filtrado.extend(bloque_tmp);
    filtrado.join("\n")
}

fn extraer_sway_conf(contenido: &str) -> String {
    let limpio = quitar_bloque_hardware(contenido, MARCA_INICIO_CONF, MARCA_FIN_CONF);
    let mut salida = Vec::new();
    let mut prof_input = 0i32;
    for linea in limpio.lines() {
        let trim = linea.trim();
        if prof_input > 0 {
            salida.push(linea);
            prof_input += delta_llaves(linea);
            if prof_input < 0 {
                prof_input = 0;
            }
            continue;
        }
        if trim.is_empty() || trim.starts_with('#') {
            continue;
        }
        if trim.starts_with("output ") || trim.starts_with("input ") {
            salida.push(linea);
            let d = delta_llaves(linea);
            if d > 0 {
                prof_input = d;
            }
        }
    }
    salida.join("\n")
}

fn extraer_niri_kdl(contenido: &str) -> String {
    let limpio = quitar_bloque_hardware(contenido, MARCA_INICIO_KDL, MARCA_FIN_KDL);
    let mut salida = Vec::new();
    let mut prof = 0i32;
    for linea in limpio.lines() {
        let trim = linea.trim();
        if prof > 0 {
            salida.push(linea);
            prof += delta_llaves(linea);
            if prof < 0 {
                prof = 0;
            }
            continue;
        }
        if trim.is_empty() || trim.starts_with("//") {
            continue;
        }
        if trim.starts_with("output ") || trim.starts_with("input ") || trim == "input {" {
            salida.push(linea);
            let d = delta_llaves(linea);
            if d > 0 {
                prof = d;
            }
        }
    }
    salida.join("\n")
}

fn comentar_lineas_hyprland_conf(contenido: &str) -> String {
    let mut out = Vec::new();
    for linea in contenido.lines() {
        let trim = linea.trim_start();
        if !trim.starts_with('#') && es_asignacion_conf(trim, "monitor") {
            out.push(format!("{PREFIJO_DESHABILITADO_CONF}{linea}"));
        } else {
            out.push(linea.to_string());
        }
    }
    let mut res = out.join("\n");
    if contenido.ends_with('\n') && !res.is_empty() {
        res.push('\n');
    }
    res
}

fn comentar_lineas_hyprland_lua(contenido: &str) -> String {
    let mut out = Vec::new();
    let mut prof = 0i32;
    for linea in contenido.lines() {
        let trim = linea.trim_start();
        if prof > 0 {
            out.push(format!("{PREFIJO_DESHABILITADO_LUA}{linea}"));
            prof += delta_parentesis(linea);
            if prof < 0 {
                prof = 0;
            }
            continue;
        }
        if !trim.starts_with("--")
            && (trim.starts_with("hl.monitor(") || trim.starts_with("hl.monitor ("))
        {
            out.push(format!("{PREFIJO_DESHABILITADO_LUA}{linea}"));
            let d = delta_parentesis(linea);
            if d > 0 {
                prof = d;
            }
        } else {
            out.push(linea.to_string());
        }
    }
    let mut res = out.join("\n");
    if contenido.ends_with('\n') && !res.is_empty() {
        res.push('\n');
    }
    res
}

fn comentar_prefijo(contenido: &str, prefijo: &str, comentario: &str) -> String {
    let mut out = Vec::new();
    for linea in contenido.lines() {
        let trim = linea.trim_start();
        if !trim.starts_with('#') && trim.starts_with(prefijo) {
            out.push(format!("{comentario}{linea}"));
        } else {
            out.push(linea.to_string());
        }
    }
    let mut res = out.join("\n");
    if contenido.ends_with('\n') && !res.is_empty() {
        res.push('\n');
    }
    res
}

fn comentar_bloque_niri(contenido: &str) -> String {
    let mut out = Vec::new();
    let mut prof = 0i32;
    for linea in contenido.lines() {
        let trim = linea.trim_start();
        if prof > 0 {
            out.push(format!("{PREFIJO_DESHABILITADO_KDL}{linea}"));
            prof += delta_llaves(linea);
            if prof < 0 {
                prof = 0;
            }
            continue;
        }
        if !trim.starts_with("//") && trim.starts_with("output ") {
            out.push(format!("{PREFIJO_DESHABILITADO_KDL}{linea}"));
            let d = delta_llaves(linea);
            if d > 0 {
                prof = d;
            }
        } else {
            out.push(linea.to_string());
        }
    }
    let mut res = out.join("\n");
    if contenido.ends_with('\n') && !res.is_empty() {
        res.push('\n');
    }
    res
}

fn escribir_atomico(destino: &Path, contenido: &str) -> Result<(), String> {
    if es_symlink(destino) {
        return Err(format!(
            "se rechaza escribir sobre enlace simbólico: {}",
            destino.display()
        ));
    }
    let padre = destino
        .parent()
        .ok_or_else(|| format!("ruta sin directorio padre: {}", destino.display()))?;
    if es_symlink(padre) {
        return Err(format!(
            "directorio padre es enlace simbólico: {}",
            padre.display()
        ));
    }
    fs::create_dir_all(padre).map_err(|e| e.to_string())?;

    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let temp = padre.join(format!(
        ".gea-hw-{}-{}.tmp",
        std::process::id(),
        CONTADOR.fetch_add(1, Ordering::Relaxed)
    ));
    let res = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        f.write_all(contenido.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&temp, destino).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&temp);
    }
    res
}

fn contar_deshabilitados(contenido: &str, prefijo: &str) -> usize {
    contenido.lines().filter(|l| l.starts_with(prefijo)).count()
}

fn prefijo_deshabilitado(c: &CompositorHardware) -> &'static str {
    match c {
        CompositorHardware::HyprlandLua => PREFIJO_DESHABILITADO_LUA,
        CompositorHardware::Niri => PREFIJO_DESHABILITADO_KDL,
        CompositorHardware::HyprlandConf
        | CompositorHardware::Sway
        | CompositorHardware::Otro(_) => PREFIJO_DESHABILITADO_CONF,
    }
}

/// Captura el hardware local del compositor detectado en `config` y lo guarda en `dir_hw`.
/// No sobrescribe un perfil existente salvo que `forzar == true`.
pub fn capturar_hardware(
    config: &Path,
    dir_hw: &Path,
    forzar: bool,
) -> Result<ResultadoCaptura, String> {
    if es_symlink(config) || es_symlink(dir_hw) {
        return Err("se rechaza seguir enlaces simbólicos al capturar hardware".into());
    }
    let compositor = detectar_compositor(config)
        .ok_or("no se encontró archivo principal de un compositor soportado")?;
    let origen = compositor.ruta_config_principal(config);
    let padre_origen = origen.parent().ok_or("config sin directorio padre")?;
    if !es_dir_real(padre_origen) || !es_archivo_regular(&origen) {
        return Err(format!(
            "archivo de compositor no es regular o es enlace simbólico: {}",
            origen.display()
        ));
    }

    fs::create_dir_all(dir_hw).map_err(|e| e.to_string())?;
    let archivo_perfil = dir_hw.join(compositor.nombre_perfil());
    if es_symlink(&archivo_perfil) {
        return Err(format!(
            "perfil de hardware es enlace simbólico: {}",
            archivo_perfil.display()
        ));
    }
    if archivo_perfil.exists() && !forzar {
        let existente = fs::read_to_string(&archivo_perfil).unwrap_or_default();
        let lineas_extraidas = existente.lines().filter(|l| !l.trim().is_empty()).count();
        return Ok(ResultadoCaptura {
            compositor,
            archivo_perfil,
            escrito: false,
            lineas_extraidas,
        });
    }

    let texto = fs::read_to_string(&origen)
        .map_err(|e| format!("no se pudo leer {}: {e}", origen.display()))?;
    let extraido = compositor.extraer(&texto);
    let lineas_extraidas = extraido.lines().filter(|l| !l.trim().is_empty()).count();
    let contenido = if extraido.is_empty() {
        String::new()
    } else {
        format!("{extraido}\n")
    };
    escribir_atomico(&archivo_perfil, &contenido)?;

    Ok(ResultadoCaptura {
        compositor,
        archivo_perfil,
        escrito: true,
        lineas_extraidas,
    })
}

/// Comenta líneas `monitor=` ajenas e inserta/actualiza de forma idempotente el bloque de hardware
/// al final del archivo principal instalado en `config` (nunca sobre copias de seguridad).
pub fn inyectar_hardware(config: &Path, dir_hw: &Path) -> Result<ResultadoInyeccion, String> {
    if es_symlink(config) || es_symlink(dir_hw) {
        return Err("se rechaza seguir enlaces simbólicos al inyectar hardware".into());
    }
    let compositor = detectar_compositor(config)
        .ok_or("no se encontró archivo principal de un compositor soportado")?;
    let archivo_perfil = dir_hw.join(compositor.nombre_perfil());
    if !es_archivo_regular(&archivo_perfil) {
        return Err(format!(
            "no existe perfil de hardware válido en {}",
            archivo_perfil.display()
        ));
    }
    let archivo_destino = compositor.ruta_config_principal(config);
    let padre_destino = archivo_destino
        .parent()
        .ok_or("destino sin directorio padre")?;
    if !es_dir_real(padre_destino) || !es_archivo_regular(&archivo_destino) {
        return Err(format!(
            "destino de hardware no es archivo regular: {}",
            archivo_destino.display()
        ));
    }

    let perfil = fs::read_to_string(&archivo_perfil)
        .map_err(|e| format!("no se pudo leer perfil {}: {e}", archivo_perfil.display()))?;
    let original = fs::read_to_string(&archivo_destino)
        .map_err(|e| format!("no se pudo leer destino {}: {e}", archivo_destino.display()))?;

    let (inicio, fin) = compositor.marcas();
    let sin_bloque = quitar_bloque_hardware(&original, inicio, fin);
    let pref = prefijo_deshabilitado(&compositor);
    let antes_comentados = contar_deshabilitados(&sin_bloque, pref);
    let comentado = compositor.comentar_monitores_ajenos(&sin_bloque);
    let despues_comentados = contar_deshabilitados(&comentado, pref);
    let monitores_comentados = despues_comentados.saturating_sub(antes_comentados);

    let mut final_txt = comentado.trim_end_matches('\n').to_string();
    if !final_txt.is_empty() {
        final_txt.push_str("\n\n");
    }
    final_txt.push_str(inicio);
    final_txt.push('\n');
    let cuerpo = perfil.trim_end_matches('\n');
    if !cuerpo.is_empty() {
        final_txt.push_str(cuerpo);
        final_txt.push('\n');
    }
    final_txt.push_str(fin);
    final_txt.push('\n');

    escribir_atomico(&archivo_destino, &final_txt)?;

    Ok(ResultadoInyeccion {
        compositor,
        archivo_destino,
        monitores_comentados,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-hw-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn captura_hyprland_conf_extrae_monitor_input_y_env() {
        let base = tmp("cap-conf");
        let cfg = base.join("config");
        let hw = base.join("hw");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.conf"),
            "general {\n  gaps_in = 5\n}\nmonitor = DP-1,2560x1440@165,0x0,1\nmonitor=HDMI-A-1,1920x1080@60,2560x0,1\nenv = LIBVA_DRIVER_NAME,nvidia\nenv=XCURSOR_SIZE,24\ninput {\n  kb_layout = es\n  follow_mouse = 1\n}\nbind = SUPER, Q, killactive\n",
        )
        .unwrap();

        let r = capturar_hardware(&cfg, &hw, false).unwrap();
        assert!(r.escrito);
        assert_eq!(r.compositor, CompositorHardware::HyprlandConf);
        let guardado = fs::read_to_string(hw.join("hyprland.conf")).unwrap();
        assert!(guardado.contains("monitor = DP-1,2560x1440@165,0x0,1"));
        assert!(guardado.contains("monitor=HDMI-A-1,1920x1080@60,2560x0,1"));
        assert!(guardado.contains("env = LIBVA_DRIVER_NAME,nvidia"));
        assert!(guardado.contains("env=XCURSOR_SIZE,24"));
        assert!(guardado.contains("kb_layout = es"));
        assert!(!guardado.contains("gaps_in"));
        assert!(!guardado.contains("killactive"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn captura_hyprland_lua_y_respeta_no_sobrescribir_sin_forzar() {
        let base = tmp("cap-lua");
        let cfg = base.join("config");
        let hw = base.join("hw");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.lua"),
            "hl.monitor({ output = \"DP-1\", mode = \"2560x1440@144\" })\nhl.env(\"XCURSOR_SIZE\", \"24\")\nhl.config({\n  general = { gaps_in = 4 }\n})\nhl.config({\n  input = {\n    kb_layout = \"es\",\n  },\n})\n",
        )
        .unwrap();

        let r1 = capturar_hardware(&cfg, &hw, false).unwrap();
        assert!(r1.escrito);
        assert_eq!(r1.compositor, CompositorHardware::HyprlandLua);
        let guardado = fs::read_to_string(hw.join("hyprland.lua")).unwrap();
        assert!(guardado.contains("hl.monitor("));
        assert!(guardado.contains("hl.env("));
        assert!(guardado.contains("kb_layout = \"es\""));
        assert!(!guardado.contains("gaps_in"));

        // Sin forzar no sobrescribe un perfil personalizado.
        fs::write(
            hw.join("hyprland.lua"),
            "hl.monitor({ output = \"PERSONAL\" })\n",
        )
        .unwrap();
        let r2 = capturar_hardware(&cfg, &hw, false).unwrap();
        assert!(!r2.escrito);
        assert!(fs::read_to_string(hw.join("hyprland.lua"))
            .unwrap()
            .contains("PERSONAL"));

        // Con forzar sí sobrescribe.
        let r3 = capturar_hardware(&cfg, &hw, true).unwrap();
        assert!(r3.escrito);
        assert!(fs::read_to_string(hw.join("hyprland.lua"))
            .unwrap()
            .contains("DP-1"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn inyeccion_comenta_monitores_ajenos_y_es_idempotente() {
        let base = tmp("inyectar");
        let cfg = base.join("config");
        let hw = base.join("hw");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::create_dir_all(&hw).unwrap();
        fs::write(
            hw.join("hyprland.conf"),
            "monitor = DP-1,2560x1440@165,0x0,1\nenv = XCURSOR_SIZE,24\n",
        )
        .unwrap();
        fs::write(
            cfg.join("hypr/hyprland.conf"),
            "monitor = eDP-1,1920x1080@60,0x0,1\nmonitor=HDMI-A-2,1280x720@60,0x0,1\ngeneral { gaps_in = 8 }\n",
        )
        .unwrap();

        let r1 = inyectar_hardware(&cfg, &hw).unwrap();
        assert_eq!(r1.monitores_comentados, 2);
        let tras_1 = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert!(tras_1.contains("# [gea-disabled] monitor = eDP-1,1920x1080@60,0x0,1"));
        assert!(tras_1.contains("# [gea-disabled] monitor=HDMI-A-2,1280x720@60,0x0,1"));
        assert_eq!(tras_1.matches(MARCA_INICIO_CONF).count(), 1);
        assert_eq!(tras_1.matches(MARCA_FIN_CONF).count(), 1);

        // Segunda ejecución idéntica: no duplica bloque ni vuelve a comentar.
        let r2 = inyectar_hardware(&cfg, &hw).unwrap();
        assert_eq!(r2.monitores_comentados, 0);
        let tras_2 = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert_eq!(tras_1, tras_2);
        fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_symlinks_en_captura_e_inyeccion() {
        let base = tmp("symlink");
        let cfg = base.join("config");
        let hw = base.join("hw");
        let real = base.join("real.conf");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::create_dir_all(&hw).unwrap();
        fs::write(&real, "monitor = DP-1,1920x1080@60,0x0,1\n").unwrap();
        std::os::unix::fs::symlink(&real, cfg.join("hypr/hyprland.conf")).unwrap();

        assert!(capturar_hardware(&cfg, &hw, true).is_err());
        fs::write(
            hw.join("hyprland.conf"),
            "monitor = DP-2,1920x1080@60,0x0,1\n",
        )
        .unwrap();
        assert!(inyectar_hardware(&cfg, &hw).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
