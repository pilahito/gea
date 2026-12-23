//! Personalización visual reversible sin modificar los archivos originales del autor.
//!
//! Guarda los ajustes en `~/.config/gea/personalizacion/ajustes.json` y los inyecta en un
//! bloque delimitado idempotente **siempre antes** del bloque `GEA HARDWARE START/END` en el
//! compositor, además de sincronizar colores en GTK (`gtk-3.0`/`gtk-4.0`) y Kitty.

use crate::hardware::{self, AdaptadorHardware, CompositorHardware};
use crate::paleta::Rgb;
use crate::{biblioteca, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MARCA_INICIO_CONF: &str = "# >>> GEA PERSONALIZACION START";
pub const MARCA_FIN_CONF: &str = "# <<< GEA PERSONALIZACION END";
pub const MARCA_INICIO_LUA: &str = "-- >>> GEA PERSONALIZACION START";
pub const MARCA_FIN_LUA: &str = "-- <<< GEA PERSONALIZACION END";
pub const MARCA_INICIO_KDL: &str = "// >>> GEA PERSONALIZACION START";
pub const MARCA_FIN_KDL: &str = "// <<< GEA PERSONALIZACION END";
pub const MARCA_INICIO_CSS: &str = "/* >>> GEA PERSONALIZACION START */";
pub const MARCA_FIN_CSS: &str = "/* <<< GEA PERSONALIZACION END */";

pub const ARCHIVO_AJUSTES: &str = "ajustes.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ColoresSincronizados {
    pub fondo: String,
    pub texto: String,
    pub acento: String,
    #[serde(default)]
    pub borde_activo: Option<String>,
    #[serde(default)]
    pub borde_inactivo: Option<String>,
}

impl ColoresSincronizados {
    pub fn validar(&self) -> Result<(), String> {
        let ok = |c: &str| Rgb::leer(c).is_some();
        if !ok(&self.fondo) || !ok(&self.texto) || !ok(&self.acento) {
            return Err("los colores base deben tener formato hexadecimal #RRGGBB".into());
        }
        if self.borde_activo.as_deref().is_some_and(|c| !ok(c))
            || self.borde_inactivo.as_deref().is_some_and(|c| !ok(c))
        {
            return Err("los colores de borde deben tener formato hexadecimal #RRGGBB".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnoVisual {
    Dia,
    Noche,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionDiaNoche {
    Desactivado,
    PospuestoPorJuego,
    Aplicar {
        turno: TurnoVisual,
        estilo: String,
        colores: Option<ColoresSincronizados>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProgramacionDiaNoche {
    #[serde(default)]
    pub activo: bool,
    #[serde(default = "hora_dia_defecto")]
    pub hora_dia: u8,
    #[serde(default = "hora_noche_defecto")]
    pub hora_noche: u8,
    #[serde(default = "estilo_dia_defecto")]
    pub estilo_dia: String,
    #[serde(default = "estilo_noche_defecto")]
    pub estilo_noche: String,
    #[serde(default)]
    pub colores_dia: Option<ColoresSincronizados>,
    #[serde(default)]
    pub colores_noche: Option<ColoresSincronizados>,
}

fn hora_dia_defecto() -> u8 {
    7
}

fn hora_noche_defecto() -> u8 {
    20
}

fn estilo_dia_defecto() -> String {
    "claro".into()
}

fn estilo_noche_defecto() -> String {
    "oscuro".into()
}

impl Default for ProgramacionDiaNoche {
    fn default() -> Self {
        Self {
            activo: false,
            hora_dia: hora_dia_defecto(),
            hora_noche: hora_noche_defecto(),
            estilo_dia: estilo_dia_defecto(),
            estilo_noche: estilo_noche_defecto(),
            colores_dia: None,
            colores_noche: None,
        }
    }
}

impl ProgramacionDiaNoche {
    pub fn validar(&self) -> Result<(), String> {
        if self.hora_dia >= 24 || self.hora_noche >= 24 {
            return Err("las horas de Día/Noche deben estar entre 0 y 23".into());
        }
        if let Some(c) = &self.colores_dia {
            c.validar()?;
        }
        if let Some(c) = &self.colores_noche {
            c.validar()?;
        }
        Ok(())
    }
}

/// Determina si una hora (0..=23) cae en el turno de día o de noche, soportando cruce de medianoche.
pub fn turno_para_hora(prog: &ProgramacionDiaNoche, hora: u8) -> TurnoVisual {
    let h = hora % 24;
    let es_dia = if prog.hora_dia < prog.hora_noche {
        h >= prog.hora_dia && h < prog.hora_noche
    } else if prog.hora_dia > prog.hora_noche {
        h >= prog.hora_dia || h < prog.hora_noche
    } else {
        true
    };
    if es_dia {
        TurnoVisual::Dia
    } else {
        TurnoVisual::Noche
    }
}

/// Evalúa si procede cambiar de estilo según la hora inyectada y el detector de juegos.
pub fn decidir_dia_noche(
    prog: &ProgramacionDiaNoche,
    hora: u8,
    hay_juego: bool,
) -> DecisionDiaNoche {
    if !prog.activo {
        return DecisionDiaNoche::Desactivado;
    }
    if hay_juego {
        return DecisionDiaNoche::PospuestoPorJuego;
    }
    match turno_para_hora(prog, hora) {
        TurnoVisual::Dia => DecisionDiaNoche::Aplicar {
            turno: TurnoVisual::Dia,
            estilo: prog.estilo_dia.clone(),
            colores: prog.colores_dia.clone(),
        },
        TurnoVisual::Noche => DecisionDiaNoche::Aplicar {
            turno: TurnoVisual::Noche,
            estilo: prog.estilo_noche.clone(),
            colores: prog.colores_noche.clone(),
        },
    }
}

/// Lee la hora local actual (0..=23) usando `date +%H`.
pub fn hora_local_actual() -> Option<u8> {
    let out = std::process::Command::new("date")
        .arg("+%H")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let h = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u8>()
        .ok()?;
    (h < 24).then_some(h)
}

/// Devuelve el nuevo turno solo si debe aplicarse ahora y es distinto de `ultimo_turno`.
pub fn evaluar_turno_pendiente(
    prog: &ProgramacionDiaNoche,
    hora: u8,
    hay_juego: bool,
    ultimo_turno: Option<TurnoVisual>,
) -> Option<(TurnoVisual, String, Option<ColoresSincronizados>)> {
    match decidir_dia_noche(prog, hora, hay_juego) {
        DecisionDiaNoche::Aplicar {
            turno,
            estilo,
            colores,
        } if ultimo_turno != Some(turno) => Some((turno, estilo, colores)),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AjustesVisuales {
    #[serde(default)]
    pub gaps_in: Option<u16>,
    #[serde(default)]
    pub gaps_out: Option<u16>,
    #[serde(default)]
    pub borde: Option<u16>,
    #[serde(default)]
    pub redondeo: Option<u16>,
    #[serde(default)]
    pub opacidad_activa: Option<f32>,
    #[serde(default)]
    pub opacidad_inactiva: Option<f32>,
    #[serde(default)]
    pub blur: Option<bool>,
    #[serde(default)]
    pub animaciones: Option<bool>,
    #[serde(default)]
    pub colores: Option<ColoresSincronizados>,
    #[serde(default)]
    pub dia_noche: Option<ProgramacionDiaNoche>,
    /// Escala porcentual preferida para barras/shells/docks gestionados por Gea (75, 100, 125, 150…).
    #[serde(default)]
    pub escala_ui: Option<u16>,
    /// Monitor objetivo preferido (`None` = automático, `"principal"`, `"secundario"` o nombre de salida).
    #[serde(default)]
    pub monitor_preferido: Option<String>,
}

impl AjustesVisuales {
    pub fn validar(&self) -> Result<(), String> {
        if let Some(o) = self.opacidad_activa {
            if !(0.1..=1.0).contains(&o) || !o.is_finite() {
                return Err("opacidad_activa debe estar entre 0.1 y 1.0".into());
            }
        }
        if let Some(o) = self.opacidad_inactiva {
            if !(0.1..=1.0).contains(&o) || !o.is_finite() {
                return Err("opacidad_inactiva debe estar entre 0.1 y 1.0".into());
            }
        }
        if let Some(c) = &self.colores {
            c.validar()?;
        }
        if let Some(dn) = &self.dia_noche {
            dn.validar()?;
        }
        if let Some(e) = self.escala_ui {
            if !(50..=300).contains(&e) {
                return Err("escala_ui debe estar entre 50% y 300%".into());
            }
        }
        if let Some(m) = &self.monitor_preferido {
            if m.contains('\n') || m.contains('\r') || m.len() > 64 {
                return Err("monitor_preferido no es válido".into());
            }
        }
        Ok(())
    }

    pub fn vacio(&self) -> bool {
        self.gaps_in.is_none()
            && self.gaps_out.is_none()
            && self.borde.is_none()
            && self.redondeo.is_none()
            && self.opacidad_activa.is_none()
            && self.opacidad_inactiva.is_none()
            && self.blur.is_none()
            && self.animaciones.is_none()
            && self.colores.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoPersonalizacion {
    pub archivos_modificados: Vec<PathBuf>,
}

/// Directorio por defecto (`$XDG_CONFIG_HOME/gea/personalizacion`).
pub fn dir_personalizacion() -> PathBuf {
    rutas::dir_personalizacion()
}

pub fn ruta_ajustes(dir_pers: &Path) -> PathBuf {
    dir_pers.join(ARCHIVO_AJUSTES)
}

fn es_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn es_archivo_regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

pub fn cargar_ajustes(dir_pers: &Path) -> Result<AjustesVisuales, String> {
    let ruta = ruta_ajustes(dir_pers);
    if es_symlink(&ruta) {
        return Err("ajustes.json no puede ser un enlace simbólico".into());
    }
    if !ruta.exists() {
        return Ok(AjustesVisuales::default());
    }
    let bytes = fs::read(&ruta).map_err(|e| format!("no se pudo leer ajustes.json: {e}"))?;
    let a: AjustesVisuales =
        serde_json::from_slice(&bytes).map_err(|e| format!("ajustes.json ilegible: {e}"))?;
    a.validar()?;
    Ok(a)
}

pub fn guardar_ajustes(dir_pers: &Path, a: &AjustesVisuales) -> Result<PathBuf, String> {
    a.validar()?;
    if es_symlink(dir_pers) {
        return Err("el directorio de personalización no puede ser un enlace simbólico".into());
    }
    let ruta = ruta_ajustes(dir_pers);
    if es_symlink(&ruta) {
        return Err("ajustes.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(&ruta, a)?;
    Ok(ruta)
}

fn quitar_bloque(contenido: &str, inicio: &str, fin: &str) -> String {
    let mut salida = Vec::new();
    let mut dentro = false;
    for linea in contenido.lines() {
        let trim = linea.trim();
        if trim == inicio {
            dentro = true;
            continue;
        }
        if dentro {
            if trim == fin {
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

/// Inserta un bloque delimitado siempre **antes** del marcador `marca_hardware` si existe;
/// en caso contrario, lo añade al final.
fn insertar_antes_de_hardware(
    contenido: &str,
    inicio: &str,
    fin: &str,
    cuerpo: &str,
    marca_hardware: Option<&str>,
) -> String {
    let limpio = quitar_bloque(contenido, inicio, fin);
    let mut bloque = String::new();
    bloque.push_str(inicio);
    bloque.push('\n');
    let c = cuerpo.trim_end_matches('\n');
    if !c.is_empty() {
        bloque.push_str(c);
        bloque.push('\n');
    }
    bloque.push_str(fin);
    bloque.push('\n');

    if let Some(hw) = marca_hardware {
        let lineas: Vec<&str> = limpio.lines().collect();
        if let Some(pos) = lineas.iter().position(|l| l.trim() == hw) {
            let antes = lineas[..pos].join("\n");
            let despues = lineas[pos..].join("\n");
            let mut out = String::new();
            let antes_trim = antes.trim_end_matches('\n');
            if !antes_trim.is_empty() {
                out.push_str(antes_trim);
                out.push_str("\n\n");
            }
            out.push_str(&bloque);
            out.push('\n');
            out.push_str(&despues);
            out.push('\n');
            return out;
        }
    }

    let mut out = limpio.trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&bloque);
    out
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
        ".gea-pers-{}-{}.tmp",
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

fn hex_sin_almohadilla(hex: &str) -> String {
    hex.trim_start_matches('#').to_ascii_lowercase()
}

fn render_hyprland_conf(a: &AjustesVisuales) -> String {
    let mut general = Vec::new();
    if let Some(v) = a.gaps_in {
        general.push(format!("    gaps_in = {v}"));
    }
    if let Some(v) = a.gaps_out {
        general.push(format!("    gaps_out = {v}"));
    }
    if let Some(v) = a.borde {
        general.push(format!("    border_size = {v}"));
    }
    if let Some(c) = &a.colores {
        let act = c.borde_activo.as_deref().unwrap_or(&c.acento);
        let inact = c.borde_inactivo.as_deref().unwrap_or(&c.fondo);
        general.push(format!(
            "    col.active_border = rgb({})",
            hex_sin_almohadilla(act)
        ));
        general.push(format!(
            "    col.inactive_border = rgb({})",
            hex_sin_almohadilla(inact)
        ));
    }

    let mut decoration = Vec::new();
    if let Some(v) = a.redondeo {
        decoration.push(format!("    rounding = {v}"));
    }
    if let Some(v) = a.opacidad_activa {
        decoration.push(format!("    active_opacity = {v:.2}"));
    }
    if let Some(v) = a.opacidad_inactiva {
        decoration.push(format!("    inactive_opacity = {v:.2}"));
    }
    if let Some(v) = a.blur {
        decoration.push(format!(
            "    blur {{\n        enabled = {}\n    }}",
            if v { "true" } else { "false" }
        ));
    }

    let mut partes = Vec::new();
    if !general.is_empty() {
        partes.push(format!("general {{\n{}\n}}", general.join("\n")));
    }
    if !decoration.is_empty() {
        partes.push(format!("decoration {{\n{}\n}}", decoration.join("\n")));
    }
    if let Some(anim) = a.animaciones {
        partes.push(format!(
            "animations {{\n    enabled = {}\n}}",
            if anim { "true" } else { "false" }
        ));
    }
    partes.join("\n")
}

fn render_hyprland_lua(a: &AjustesVisuales) -> String {
    let mut cfg = Vec::new();
    let mut general = Vec::new();
    if let Some(v) = a.gaps_in {
        general.push(format!("gaps_in = {v}"));
    }
    if let Some(v) = a.gaps_out {
        general.push(format!("gaps_out = {v}"));
    }
    if let Some(v) = a.borde {
        general.push(format!("border_size = {v}"));
    }
    if let Some(c) = &a.colores {
        let act = c.borde_activo.as_deref().unwrap_or(&c.acento);
        let inact = c.borde_inactivo.as_deref().unwrap_or(&c.fondo);
        general.push(format!(
            "col = {{ active_border = \"rgb({})\", inactive_border = \"rgb({})\" }}",
            hex_sin_almohadilla(act),
            hex_sin_almohadilla(inact)
        ));
    }
    if !general.is_empty() {
        cfg.push(format!("    general = {{ {} }},", general.join(", ")));
    }

    let mut decoration = Vec::new();
    if let Some(v) = a.redondeo {
        decoration.push(format!("rounding = {v}"));
    }
    if let Some(v) = a.opacidad_activa {
        decoration.push(format!("active_opacity = {v:.2}"));
    }
    if let Some(v) = a.opacidad_inactiva {
        decoration.push(format!("inactive_opacity = {v:.2}"));
    }
    if let Some(v) = a.blur {
        decoration.push(format!(
            "blur = {{ enabled = {} }}",
            if v { "true" } else { "false" }
        ));
    }
    if !decoration.is_empty() {
        cfg.push(format!("    decoration = {{ {} }},", decoration.join(", ")));
    }
    if let Some(anim) = a.animaciones {
        cfg.push(format!(
            "    animations = {{ enabled = {} }},",
            if anim { "true" } else { "false" }
        ));
    }
    if cfg.is_empty() {
        return String::new();
    }
    format!("hl.config({{\n{}\n}})", cfg.join("\n"))
}

fn render_sway_conf(a: &AjustesVisuales) -> String {
    let mut out = Vec::new();
    if let Some(v) = a.gaps_in {
        out.push(format!("gaps inner {v}"));
    }
    if let Some(v) = a.gaps_out {
        out.push(format!("gaps outer {v}"));
    }
    if let Some(v) = a.borde {
        out.push(format!("default_border pixel {v}"));
    }
    if let Some(c) = &a.colores {
        let act = c.borde_activo.as_deref().unwrap_or(&c.acento);
        let inact = c.borde_inactivo.as_deref().unwrap_or(&c.fondo);
        out.push(format!(
            "client.focused {act} {} {} {act} {act}",
            c.fondo, c.texto
        ));
        out.push(format!(
            "client.unfocused {inact} {} {} {inact} {inact}",
            c.fondo, c.texto
        ));
    }
    out.join("\n")
}

fn render_niri_kdl(a: &AjustesVisuales) -> String {
    let mut layout = Vec::new();
    if let Some(v) = a.gaps_in {
        layout.push(format!("    gaps {v}"));
    }
    if let Some(c) = &a.colores {
        let act = c.borde_activo.as_deref().unwrap_or(&c.acento);
        let inact = c.borde_inactivo.as_deref().unwrap_or(&c.fondo);
        layout.push(format!(
            "    focus-ring {{\n        active-color \"{act}\"\n        inactive-color \"{inact}\"\n    }}"
        ));
    }
    if layout.is_empty() {
        return String::new();
    }
    format!("layout {{\n{}\n}}", layout.join("\n"))
}

fn render_gtk_css(c: &ColoresSincronizados) -> String {
    format!(
        "@define-color window_bg_color {};\n@define-color window_fg_color {};\n@define-color view_bg_color {};\n@define-color view_fg_color {};\n@define-color accent_bg_color {};\n@define-color accent_color {};",
        c.fondo, c.texto, c.fondo, c.texto, c.acento, c.acento
    )
}

fn render_kitty_conf(c: &ColoresSincronizados, opacidad: Option<f32>) -> String {
    let mut out = vec![
        format!("background {}", c.fondo),
        format!("foreground {}", c.texto),
        format!("cursor {}", c.acento),
        format!("selection_background {}", c.acento),
        format!("selection_foreground {}", c.fondo),
    ];
    if let Some(op) = opacidad {
        out.push(format!("background_opacity {op:.2}"));
    }
    out.join("\n")
}

fn marcas_personalizacion(comp: &CompositorHardware) -> (&'static str, &'static str, &'static str) {
    match comp {
        CompositorHardware::HyprlandLua => {
            (MARCA_INICIO_LUA, MARCA_FIN_LUA, hardware::MARCA_INICIO_LUA)
        }
        CompositorHardware::Niri => (MARCA_INICIO_KDL, MARCA_FIN_KDL, hardware::MARCA_INICIO_KDL),
        CompositorHardware::HyprlandConf
        | CompositorHardware::Sway
        | CompositorHardware::Otro(_) => (
            MARCA_INICIO_CONF,
            MARCA_FIN_CONF,
            hardware::MARCA_INICIO_CONF,
        ),
    }
}

fn verificar_sin_symlink_compositor(config: &Path) -> Result<(), String> {
    for rel in [
        "hypr",
        "hypr/hyprland.lua",
        "hypr/hyprland.conf",
        "sway",
        "sway/config",
        "niri",
        "niri/config.kdl",
    ] {
        let p = config.join(rel);
        if es_symlink(&p) {
            return Err(format!(
                "se rechaza seguir enlace simbólico en compositor: {}",
                p.display()
            ));
        }
    }
    Ok(())
}

/// Aplica los ajustes visuales al compositor detectado en `config` (siempre **antes** del bloque
/// `GEA HARDWARE START/END`) y sincroniza colores en GTK y Kitty cuando hay paleta definida.
pub fn aplicar_personalizacion(
    config: &Path,
    a: &AjustesVisuales,
) -> Result<ResultadoPersonalizacion, String> {
    a.validar()?;
    if es_symlink(config) {
        return Err("se rechaza seguir enlaces simbólicos en config".into());
    }
    verificar_sin_symlink_compositor(config)?;
    if a.vacio() {
        return Ok(ResultadoPersonalizacion {
            archivos_modificados: Vec::new(),
        });
    }

    let mut modificados = Vec::new();

    if let Some(comp) = hardware::detectar_compositor(config) {
        let ruta_comp = comp.ruta_config_principal(config);
        if !es_archivo_regular(&ruta_comp) {
            return Err(format!(
                "archivo principal del compositor no es regular: {}",
                ruta_comp.display()
            ));
        }
        let cuerpo = match comp {
            CompositorHardware::HyprlandConf => render_hyprland_conf(a),
            CompositorHardware::HyprlandLua => render_hyprland_lua(a),
            CompositorHardware::Sway => render_sway_conf(a),
            CompositorHardware::Niri => render_niri_kdl(a),
            CompositorHardware::Otro(_) => String::new(),
        };
        if !cuerpo.is_empty() {
            let (ini, fin, marca_hw) = marcas_personalizacion(&comp);
            let actual = fs::read_to_string(&ruta_comp)
                .map_err(|e| format!("no se pudo leer {}: {e}", ruta_comp.display()))?;
            let nuevo = insertar_antes_de_hardware(&actual, ini, fin, &cuerpo, Some(marca_hw));
            escribir_atomico(&ruta_comp, &nuevo)?;
            modificados.push(ruta_comp);
        }
    }

    if let Some(colores) = &a.colores {
        let css = render_gtk_css(colores);
        for rel in ["gtk-3.0/gtk.css", "gtk-4.0/gtk.css"] {
            let ruta_gtk = config.join(rel);
            if es_symlink(&ruta_gtk) {
                return Err(format!(
                    "archivo GTK es un enlace simbólico: {}",
                    ruta_gtk.display()
                ));
            }
            let actual = if ruta_gtk.exists() {
                fs::read_to_string(&ruta_gtk).map_err(|e| e.to_string())?
            } else {
                String::new()
            };
            let nuevo =
                insertar_antes_de_hardware(&actual, MARCA_INICIO_CSS, MARCA_FIN_CSS, &css, None);
            escribir_atomico(&ruta_gtk, &nuevo)?;
            modificados.push(ruta_gtk);
        }

        let ruta_kitty = config.join("kitty/kitty.conf");
        if es_symlink(&ruta_kitty) {
            return Err(format!(
                "archivo Kitty es un enlace simbólico: {}",
                ruta_kitty.display()
            ));
        }
        let kitty_body = render_kitty_conf(colores, a.opacidad_activa);
        let actual = if ruta_kitty.exists() {
            fs::read_to_string(&ruta_kitty).map_err(|e| e.to_string())?
        } else {
            String::new()
        };
        let nuevo = insertar_antes_de_hardware(
            &actual,
            MARCA_INICIO_CONF,
            MARCA_FIN_CONF,
            &kitty_body,
            None,
        );
        escribir_atomico(&ruta_kitty, &nuevo)?;
        modificados.push(ruta_kitty);
    }

    Ok(ResultadoPersonalizacion {
        archivos_modificados: modificados,
    })
}

/// Restablece al estilo original del autor eliminando únicamente los bloques
/// `GEA PERSONALIZACION START/END` sin tocar los ajustes del autor ni el bloque de hardware.
pub fn restablecer_personalizacion(
    config: &Path,
    dir_pers: &Path,
) -> Result<ResultadoPersonalizacion, String> {
    if es_symlink(config) || es_symlink(dir_pers) {
        return Err("se rechaza seguir enlaces simbólicos al restablecer".into());
    }
    verificar_sin_symlink_compositor(config)?;
    let mut modificados = Vec::new();

    if let Some(comp) = hardware::detectar_compositor(config) {
        let ruta_comp = comp.ruta_config_principal(config);
        if es_archivo_regular(&ruta_comp) {
            let (ini, fin, _) = marcas_personalizacion(&comp);
            let actual = fs::read_to_string(&ruta_comp).map_err(|e| e.to_string())?;
            if actual.contains(ini) {
                let limpio = quitar_bloque(&actual, ini, fin);
                let limpio = limpio.replace("\n\n\n", "\n\n");
                escribir_atomico(&ruta_comp, &limpio)?;
                modificados.push(ruta_comp);
            }
        }
    }

    for (rel, ini, fin) in [
        ("gtk-3.0/gtk.css", MARCA_INICIO_CSS, MARCA_FIN_CSS),
        ("gtk-4.0/gtk.css", MARCA_INICIO_CSS, MARCA_FIN_CSS),
        ("kitty/kitty.conf", MARCA_INICIO_CONF, MARCA_FIN_CONF),
    ] {
        let p = config.join(rel);
        if es_archivo_regular(&p) {
            let actual = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            if actual.contains(ini) {
                let limpio = quitar_bloque(&actual, ini, fin);
                escribir_atomico(&p, &limpio)?;
                modificados.push(p);
            }
        }
    }

    let ajustes = ruta_ajustes(dir_pers);
    if es_archivo_regular(&ajustes) {
        fs::remove_file(&ajustes).map_err(|e| e.to_string())?;
    }

    Ok(ResultadoPersonalizacion {
        archivos_modificados: modificados,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-pers-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn ejemplo_ajustes() -> AjustesVisuales {
        AjustesVisuales {
            gaps_in: Some(6),
            gaps_out: Some(12),
            borde: Some(2),
            redondeo: Some(10),
            opacidad_activa: Some(0.95),
            opacidad_inactiva: Some(0.85),
            blur: Some(true),
            animaciones: Some(false),
            colores: Some(ColoresSincronizados {
                fondo: "#1e1e2e".into(),
                texto: "#cdd6f4".into(),
                acento: "#89b4fa".into(),
                borde_activo: Some("#89b4fa".into()),
                borde_inactivo: Some("#313244".into()),
            }),
            dia_noche: None,
            escala_ui: None,
            monitor_preferido: None,
        }
    }

    #[test]
    fn guarda_carga_y_valida_ajustes() {
        let base = tmp("ajustes");
        let dir = base.join("pers");
        let a = ejemplo_ajustes();
        guardar_ajustes(&dir, &a).unwrap();
        let cargado = cargar_ajustes(&dir).unwrap();
        assert_eq!(cargado, a);

        let mut malo = a;
        malo.opacidad_activa = Some(1.5);
        assert!(guardar_ajustes(&dir, &malo).is_err());

        malo.opacidad_activa = Some(0.9);
        malo.colores.as_mut().unwrap().acento = "no-es-hex".into();
        assert!(guardar_ajustes(&dir, &malo).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn inyecta_antes_de_hardware_es_idempotente_y_restablece_limpio() {
        let base = tmp("orden-conf");
        let cfg = base.join("config");
        let pers = base.join("pers");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.conf"),
            "bind = SUPER, Q, killactive\n\n# >>> GEA HARDWARE START\nmonitor = DP-1,2560x1440@165,0x0,1\n# <<< GEA HARDWARE END\n",
        )
        .unwrap();

        let a = ejemplo_ajustes();
        guardar_ajustes(&pers, &a).unwrap();
        aplicar_personalizacion(&cfg, &a).unwrap();
        let tras_1 = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        let pos_pers = tras_1.find(MARCA_INICIO_CONF).unwrap();
        let pos_hw = tras_1.find(hardware::MARCA_INICIO_CONF).unwrap();
        assert!(
            pos_pers < pos_hw,
            "personalización debe ir siempre antes del bloque de hardware"
        );
        assert!(tras_1.contains("rounding = 10"));
        assert!(tras_1.contains("active_opacity = 0.95"));

        // Segunda aplicación idéntica (sin duplicar bloques).
        aplicar_personalizacion(&cfg, &a).unwrap();
        let tras_2 = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert_eq!(tras_1, tras_2);
        assert_eq!(tras_2.matches(MARCA_INICIO_CONF).count(), 1);

        // Colores sincronizados en GTK y Kitty.
        let gtk4 = fs::read_to_string(cfg.join("gtk-4.0/gtk.css")).unwrap();
        let gtk3 = fs::read_to_string(cfg.join("gtk-3.0/gtk.css")).unwrap();
        let kitty = fs::read_to_string(cfg.join("kitty/kitty.conf")).unwrap();
        assert!(gtk4.contains("@define-color accent_color #89b4fa;"));
        assert!(gtk3.contains("@define-color window_bg_color #1e1e2e;"));
        assert!(kitty.contains("background #1e1e2e"));
        assert!(kitty.contains("background_opacity 0.95"));

        // Restablecer quita solo personalización y mantiene autor + hardware.
        restablecer_personalizacion(&cfg, &pers).unwrap();
        let final_hypr = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert!(!final_hypr.contains(MARCA_INICIO_CONF));
        assert!(final_hypr.contains("bind = SUPER, Q, killactive"));
        assert!(final_hypr.contains(hardware::MARCA_INICIO_CONF));
        assert!(!ruta_ajustes(&pers).exists());
        assert!(!fs::read_to_string(cfg.join("gtk-4.0/gtk.css"))
            .unwrap()
            .contains(MARCA_INICIO_CSS));
        assert!(!fs::read_to_string(cfg.join("kitty/kitty.conf"))
            .unwrap()
            .contains(MARCA_INICIO_CONF));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn inyecta_hyprland_lua_antes_de_hardware() {
        let base = tmp("orden-lua");
        let cfg = base.join("config");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.lua"),
            "-- autor\n\n-- >>> GEA HARDWARE START\nhl.monitor({ output = \"DP-1\" })\n-- <<< GEA HARDWARE END\n",
        )
        .unwrap();

        let a = AjustesVisuales {
            redondeo: Some(8),
            blur: Some(false),
            ..Default::default()
        };
        aplicar_personalizacion(&cfg, &a).unwrap();
        let texto = fs::read_to_string(cfg.join("hypr/hyprland.lua")).unwrap();
        assert!(
            texto.find(MARCA_INICIO_LUA).unwrap() < texto.find(hardware::MARCA_INICIO_LUA).unwrap()
        );
        assert!(texto.contains("rounding = 8"));
        assert!(texto.contains("blur = { enabled = false }"));
        fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_symlinks_en_personalizacion() {
        let base = tmp("symlink");
        let cfg = base.join("config");
        let pers = base.join("pers");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::create_dir_all(&pers).unwrap();
        let fuera = base.join("fuera.conf");
        fs::write(&fuera, "x\n").unwrap();
        std::os::unix::fs::symlink(&fuera, cfg.join("hypr/hyprland.conf")).unwrap();

        assert!(aplicar_personalizacion(&cfg, &ejemplo_ajustes()).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn dia_noche_respeta_franja_medianoche_y_pausa_en_juegos() {
        let mut p = ProgramacionDiaNoche {
            activo: true,
            hora_dia: 7,
            hora_noche: 20,
            estilo_dia: "claro".into(),
            estilo_noche: "oscuro".into(),
            colores_dia: None,
            colores_noche: None,
        };
        assert!(matches!(
            decidir_dia_noche(&p, 10, false),
            DecisionDiaNoche::Aplicar {
                turno: TurnoVisual::Dia,
                ..
            }
        ));
        assert!(matches!(
            decidir_dia_noche(&p, 22, false),
            DecisionDiaNoche::Aplicar {
                turno: TurnoVisual::Noche,
                ..
            }
        ));
        assert_eq!(
            decidir_dia_noche(&p, 10, true),
            DecisionDiaNoche::PospuestoPorJuego
        );

        // Cruce de medianoche: día de 22:00 a 06:00.
        p.hora_dia = 22;
        p.hora_noche = 6;
        assert_eq!(turno_para_hora(&p, 23), TurnoVisual::Dia);
        assert_eq!(turno_para_hora(&p, 2), TurnoVisual::Dia);
        assert_eq!(turno_para_hora(&p, 12), TurnoVisual::Noche);

        p.activo = false;
        assert_eq!(
            decidir_dia_noche(&p, 10, false),
            DecisionDiaNoche::Desactivado
        );
        assert!(evaluar_turno_pendiente(&p, 10, false, None).is_none());

        p.activo = true;
        p.hora_dia = 7;
        p.hora_noche = 20;
        let prim = evaluar_turno_pendiente(&p, 10, false, None);
        assert!(matches!(prim, Some((TurnoVisual::Dia, _, _))));
        // Mismo turno -> no repite escritura innecesaria.
        assert!(evaluar_turno_pendiente(&p, 11, false, Some(TurnoVisual::Dia)).is_none());
        // Cambio de turno -> sí aplica.
        let seg = evaluar_turno_pendiente(&p, 21, false, Some(TurnoVisual::Dia));
        assert!(matches!(seg, Some((TurnoVisual::Noche, _, _))));
        // Con juego abierto -> pospone incluso si toca cambiar.
        assert!(evaluar_turno_pendiente(&p, 21, true, Some(TurnoVisual::Dia)).is_none());
    }

    #[test]
    fn escala_y_monitor_se_validan_y_no_pisan_hardware() {
        let base = tmp("escala-mon");
        let cfg = base.join("config");
        let pers = base.join("pers");
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        let hw_bloque = "# >>> GEA HARDWARE START\nmonitor = DP-1,2560x1440@165,0x0,1\n# <<< GEA HARDWARE END\n";
        fs::write(cfg.join("hypr/hyprland.conf"), hw_bloque).unwrap();

        let mut a = AjustesVisuales {
            escala_ui: Some(125),
            monitor_preferido: Some("secundario".into()),
            dia_noche: Some(ProgramacionDiaNoche {
                activo: true,
                hora_dia: 8,
                hora_noche: 21,
                ..Default::default()
            }),
            ..Default::default()
        };
        guardar_ajustes(&pers, &a).unwrap();
        let cargado = cargar_ajustes(&pers).unwrap();
        assert_eq!(cargado.escala_ui, Some(125));
        assert_eq!(cargado.monitor_preferido.as_deref(), Some("secundario"));

        aplicar_personalizacion(&cfg, &a).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap(),
            hw_bloque
        );

        a.escala_ui = Some(10);
        assert!(guardar_ajustes(&pers, &a).is_err());
        a.escala_ui = Some(100);
        a.dia_noche.as_mut().unwrap().hora_dia = 25;
        assert!(guardar_ajustes(&pers, &a).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
