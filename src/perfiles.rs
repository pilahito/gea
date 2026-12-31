//! Perfiles de escritorio propios y guardados (`~/.local/share/gea/perfiles/<id>/perfil.json`).
//! Permite crear, guardar el estado actual (con el fondo de cada monitor), editar, duplicar,
//! eliminar y aplicar perfiles pasando por copia de seguridad SHA-256, hardware y auto-rollback.

use crate::hardware::AdaptadorHardware;
use crate::personalizacion::{self, AjustesVisuales};
use crate::{biblioteca, fondos_perfil, hardware, rutas};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const ARCHIVO_PERFIL: &str = "perfil.json";
pub const ARCHIVO_PREVIEW: &str = "preview.png";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrigenPerfil {
    Descargado,
    Creado,
    Guardado,
}

impl OrigenPerfil {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Descargado => "Descargado",
            Self::Creado => "Creado",
            Self::Guardado => "Guardado",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Perfil {
    pub id: String,
    pub nombre: String,
    #[serde(default)]
    pub descripcion: String,
    pub origen: OrigenPerfil,
    #[serde(default)]
    pub compositor: String,
    #[serde(default)]
    pub fondo: Option<String>,
    /// Monitor → fondo guardado en la carpeta del perfil (`*` = todos).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fondos_monitor: BTreeMap<String, String>,
    #[serde(default)]
    pub ajustes: AjustesVisuales,
    #[serde(default)]
    pub widgets: Vec<String>,
    #[serde(default)]
    pub complementos: Vec<String>,
    #[serde(default)]
    pub activo: bool,
    #[serde(default)]
    pub fecha_utc: String,
}

pub fn dir_perfiles() -> PathBuf {
    rutas::dir_perfiles()
}

pub fn id_seguro(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && !id.starts_with('.')
        && !id.contains("..")
        && !id.contains(['/', '\\', '\0', '\n', '\r'])
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn slug_nombre(nombre: &str) -> String {
    let mut s = String::new();
    for ch in nombre.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "perfil".to_string()
    } else {
        s.chars().take(48).collect()
    }
}

fn es_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn timestamp_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn fecha_utc_iso() -> String {
    let segs = timestamp_secs();
    let dias = (segs / 86_400) as i64;
    let resto = segs % 86_400;
    let h = resto / 3_600;
    let m = (resto % 3_600) / 60;
    let s = resto % 60;
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if mo <= 2 { 1 } else { 0 };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn id_unico(dir_base: &Path, nombre: &str) -> String {
    let base = slug_nombre(nombre);
    if !dir_base.join(&base).exists() {
        return base;
    }
    let mut n = 2;
    loop {
        let cand = format!("{base}-{n}");
        if !dir_base.join(&cand).exists() {
            return cand;
        }
        n += 1;
    }
}

pub fn ruta_preview(dir_base: &Path, id: &str) -> Option<PathBuf> {
    if !id_seguro(id) {
        return None;
    }
    let p = dir_base.join(id).join(ARCHIVO_PREVIEW);
    fs::symlink_metadata(&p)
        .is_ok_and(|m| m.is_file())
        .then_some(p)
}

pub fn guardar_perfil_en(dir_base: &Path, p: &Perfil) -> Result<PathBuf, String> {
    if !id_seguro(&p.id) {
        return Err(format!("id de perfil no seguro: {}", p.id));
    }
    if p.nombre.trim().is_empty() {
        return Err("el perfil debe tener un nombre".into());
    }
    p.ajustes.validar()?;
    if es_symlink(dir_base) {
        return Err("el directorio de perfiles no puede ser un enlace simbólico".into());
    }
    let carpeta = dir_base.join(&p.id);
    if es_symlink(&carpeta) {
        return Err("la carpeta del perfil no puede ser un enlace simbólico".into());
    }
    let archivo = carpeta.join(ARCHIVO_PERFIL);
    if es_symlink(&archivo) {
        return Err("perfil.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(&archivo, p)?;
    Ok(carpeta)
}

pub fn cargar_perfil_en(dir_base: &Path, id: &str) -> Result<Perfil, String> {
    if !id_seguro(id) {
        return Err(format!("id de perfil no seguro: {id}"));
    }
    let archivo = dir_base.join(id).join(ARCHIVO_PERFIL);
    if es_symlink(&archivo) {
        return Err("perfil.json no puede ser un enlace simbólico".into());
    }
    let bytes = fs::read(&archivo).map_err(|e| format!("no se pudo leer {id}: {e}"))?;
    let p: Perfil = serde_json::from_slice(&bytes).map_err(|e| format!("perfil inválido: {e}"))?;
    if !id_seguro(&p.id) || p.id != id {
        return Err("identificador de perfil manipulado".into());
    }
    p.ajustes.validar()?;
    Ok(p)
}

pub fn listar_perfiles_en(dir_base: &Path) -> Vec<Perfil> {
    if !dir_base.exists() || es_symlink(dir_base) {
        return Vec::new();
    }
    let mut salida = Vec::new();
    let Ok(rd) = fs::read_dir(dir_base) else {
        return Vec::new();
    };
    for e in rd.flatten() {
        if !fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let id = e.file_name().to_string_lossy().into_owned();
        if let Ok(p) = cargar_perfil_en(dir_base, &id) {
            salida.push(p);
        }
    }
    salida.sort_by(|a, b| {
        b.activo
            .cmp(&a.activo)
            .then_with(|| a.nombre.cmp(&b.nombre))
    });
    salida
}

/// Crea un perfil propio a partir de un `Perfil` (rellenando id, origen y fecha).
pub fn crear_perfil_en(dir_base: &Path, mut base_perfil: Perfil) -> Result<Perfil, String> {
    base_perfil.ajustes.validar()?;
    if base_perfil.nombre.trim().is_empty() {
        return Err("el nombre del perfil no puede estar vacío".into());
    }
    base_perfil.id = id_unico(dir_base, &base_perfil.nombre);
    base_perfil.nombre = base_perfil.nombre.trim().to_string();
    base_perfil.descripcion = base_perfil.descripcion.trim().to_string();
    base_perfil.compositor = base_perfil.compositor.trim().to_string();
    base_perfil.origen = OrigenPerfil::Creado;
    base_perfil.activo = false;
    base_perfil.fecha_utc = fecha_utc_iso();
    guardar_perfil_en(dir_base, &base_perfil)?;
    Ok(base_perfil)
}

/// Guarda un snapshot del escritorio actual (compositor detectado, ajustes visuales y capas),
/// y opcionalmente el fondo de cada monitor. El `bool` devuelto indica si se guardó alguno.
pub fn guardar_actual_en(
    dir_base: &Path,
    config: &Path,
    dir_pers: &Path,
    nombre: &str,
    descripcion: &str,
    capas: (Vec<String>, Vec<String>),
    guardar_fondos: bool,
) -> Result<(Perfil, bool), String> {
    let (widgets, complementos) = capas;
    if nombre.trim().is_empty() {
        return Err("el nombre del perfil no puede estar vacío".into());
    }
    let compositor = hardware::detectar_compositor(config)
        .map(|c| match c {
            hardware::CompositorHardware::HyprlandConf
            | hardware::CompositorHardware::HyprlandLua => "Hyprland".to_string(),
            hardware::CompositorHardware::Sway => "Sway".to_string(),
            hardware::CompositorHardware::Niri => "Niri".to_string(),
            hardware::CompositorHardware::Otro(o) => o,
        })
        .unwrap_or_else(|| "Wayland".to_string());
    let ajustes = personalizacion::cargar_ajustes(dir_pers).unwrap_or_default();
    let id = id_unico(dir_base, nombre);
    let mut p = Perfil {
        id: id.clone(),
        nombre: nombre.trim().to_string(),
        descripcion: descripcion.trim().to_string(),
        origen: OrigenPerfil::Guardado,
        compositor,
        fondo: None,
        fondos_monitor: BTreeMap::new(),
        ajustes,
        widgets,
        complementos,
        activo: false,
        fecha_utc: fecha_utc_iso(),
    };
    let carpeta = guardar_perfil_en(dir_base, &p)?;

    // Se guardan los fondos originales de cada monitor, no una captura de pantalla.
    let mut con_fondo = false;
    if guardar_fondos {
        let actuales = fondos_perfil::actuales();
        if !actuales.is_empty() {
            p.fondos_monitor = fondos_perfil::guardar(&carpeta, &actuales)?;
            p.fondo = p.fondos_monitor.values().next().cloned();
            guardar_perfil_en(dir_base, &p)?;
            fondos_perfil::crear_miniatura(
                &carpeta,
                &carpeta.join(ARCHIVO_PREVIEW),
                &p.fondos_monitor,
            );
            con_fondo = true;
        }
    }
    Ok((p, con_fondo))
}

/// Fondos del perfil listos para aplicar: los guardados por monitor o, si no hay, `fondo`.
pub fn fondos_de(dir_base: &Path, p: &Perfil) -> BTreeMap<String, PathBuf> {
    let carpeta = dir_base.join(&p.id);
    let mut r: BTreeMap<String, PathBuf> = p
        .fondos_monitor
        .iter()
        .filter_map(|(m, g)| Some((m.clone(), fondos_perfil::resolver(&carpeta, g)?)))
        .collect();
    if r.is_empty() {
        let unico = p
            .fondo
            .as_deref()
            .and_then(|f| fondos_perfil::resolver(&carpeta, f));
        r.extend(unico.map(|f| ("*".to_string(), f)));
    }
    r
}

pub fn editar_perfil_en(
    dir_base: &Path,
    id: &str,
    nombre: &str,
    descripcion: &str,
    ajustes: AjustesVisuales,
    widgets: Vec<String>,
    complementos: Vec<String>,
) -> Result<Perfil, String> {
    let mut p = cargar_perfil_en(dir_base, id)?;
    if nombre.trim().is_empty() {
        return Err("el nombre no puede estar vacío".into());
    }
    ajustes.validar()?;
    p.nombre = nombre.trim().to_string();
    p.descripcion = descripcion.trim().to_string();
    p.ajustes = ajustes;
    p.widgets = widgets;
    p.complementos = complementos;
    guardar_perfil_en(dir_base, &p)?;
    Ok(p)
}

pub fn duplicar_perfil_en(dir_base: &Path, id: &str) -> Result<Perfil, String> {
    let orig = cargar_perfil_en(dir_base, id)?;
    let nuevo_nombre = format!("{} (copia)", orig.nombre);
    let nuevo_id = id_unico(dir_base, &nuevo_nombre);
    let copia = Perfil {
        id: nuevo_id.clone(),
        nombre: nuevo_nombre,
        origen: OrigenPerfil::Creado,
        activo: false,
        fecha_utc: fecha_utc_iso(),
        ..orig
    };
    let carpeta = guardar_perfil_en(dir_base, &copia)?;
    if let Some(prev) = ruta_preview(dir_base, id) {
        let _ = fs::copy(prev, carpeta.join(ARCHIVO_PREVIEW));
    }
    for g in copia
        .fondos_monitor
        .values()
        .filter(|g| !g.starts_with('/'))
    {
        if let Some(f) = fondos_perfil::resolver(&dir_base.join(id), g) {
            fs::copy(f, carpeta.join(g)).map_err(|e| format!("no se pudo copiar el fondo: {e}"))?;
        }
    }
    Ok(copia)
}

pub fn eliminar_perfil_en(dir_base: &Path, id: &str) -> Result<(), String> {
    if !id_seguro(id) {
        return Err(format!("id de perfil no seguro: {id}"));
    }
    let carpeta = dir_base.join(id);
    if !carpeta.exists() {
        return Ok(());
    }
    if es_symlink(&carpeta) {
        return Err("no se elimina un enlace simbólico".into());
    }
    fs::remove_dir_all(&carpeta).map_err(|e| format!("no se pudo eliminar {id}: {e}"))
}

fn marcar_activo_en(dir_base: &Path, id_activo: &str) {
    for mut p in listar_perfiles_en(dir_base) {
        let nuevo = p.id == id_activo;
        if p.activo != nuevo {
            p.activo = nuevo;
            let _ = guardar_perfil_en(dir_base, &p);
        }
    }
}

/// Añade un widget o complemento al perfil indicado, evitando duplicados sin distinguir mayúsculas.
pub fn agregar_complemento_en(
    dir_base: &Path,
    id: &str,
    nombre: &str,
    es_widget: bool,
) -> Result<Perfil, String> {
    let limpio = nombre.trim();
    if limpio.is_empty() {
        return Err("el nombre del elemento no puede estar vacío".into());
    }
    let mut p = cargar_perfil_en(dir_base, id)?;
    let destino = if es_widget {
        &mut p.widgets
    } else {
        &mut p.complementos
    };
    if !destino.iter().any(|x| x.eq_ignore_ascii_case(limpio)) {
        destino.push(limpio.to_string());
        guardar_perfil_en(dir_base, &p)?;
    }
    Ok(p)
}

/// Aplica un perfil propio o guardado protegiendo la capa de hardware y generando copia SHA-256
/// cuando existe configuración del compositor en `config`.
pub fn aplicar_perfil_en(
    dir_base: &Path,
    id: &str,
    config: &Path,
    dir_pers: &Path,
    dir_hw: &Path,
    dir_copias: &Path,
) -> Result<(Perfil, Option<PathBuf>), String> {
    aplicar_perfil_con_opciones_en(dir_base, id, config, dir_pers, dir_copias, Some(dir_hw))
}

/// Variante de `aplicar_perfil_en` donde `dir_hw = None` omite la inyección de hardware.
pub fn aplicar_perfil_con_opciones_en(
    dir_base: &Path,
    id: &str,
    config: &Path,
    dir_pers: &Path,
    dir_copias: &Path,
    dir_hw: Option<&Path>,
) -> Result<(Perfil, Option<PathBuf>), String> {
    let p = cargar_perfil_en(dir_base, id)?;
    if es_symlink(config) {
        return Err("se rechaza seguir enlaces simbólicos en config".into());
    }

    // Si hay archivo principal de compositor, respalda su estado actual en copias/ con SHA-256.
    let mut copia_creada = None;
    if let Some(comp) = hardware::detectar_compositor(config) {
        if let Some(hw) = dir_hw {
            let _ = hardware::capturar_hardware(config, hw, false);
        }
        let archivo_comp = comp.ruta_config_principal(config);
        if fs::symlink_metadata(&archivo_comp).is_ok_and(|m| m.is_file()) {
            let copia_id = format!("perfil-{}-{}", p.id, timestamp_secs());
            let dir_copia = dir_copias.join(&copia_id);
            fs::create_dir_all(&dir_copia).map_err(|e| e.to_string())?;
            let carpeta_comp = archivo_comp
                .parent()
                .and_then(|d| d.file_name())
                .ok_or("compositor sin carpeta")?;
            let destino_respaldo = dir_copia.join(carpeta_comp);
            fs::create_dir_all(&destino_respaldo).map_err(|e| e.to_string())?;
            let nombre_arch = archivo_comp.file_name().ok_or("archivo sin nombre")?;
            let arch_copia = destino_respaldo.join(nombre_arch);
            fs::copy(&archivo_comp, &arch_copia).map_err(|e| e.to_string())?;

            let mut hashes_copia = std::collections::BTreeMap::new();
            let hash_orig = crate::sha256::sha256_archivo(&arch_copia)
                .map_err(|e| format!("no se pudo calcular SHA-256 de la copia: {e}"))?;
            hashes_copia.insert(nombre_arch.to_string_lossy().into_owned(), hash_orig);
            let manifiesto = crate::instalar::Manifiesto {
                version: crate::instalar::VERSION_MANIFIESTO,
                fecha_utc: fecha_utc_iso(),
                destino: config.to_string_lossy().into_owned(),
                entradas: vec![crate::instalar::EntradaManifiesto {
                    tipo: "reemplazado".into(),
                    nombre: carpeta_comp.to_string_lossy().into_owned(),
                    destino_dir: None,
                    hashes_copia,
                    hashes_instalados: std::collections::BTreeMap::new(),
                }],
            };
            biblioteca::guardar_json(
                &dir_copia.join(crate::instalar::ARCHIVO_MANIFIESTO_JSON),
                &manifiesto,
            )?;
            let _ = fs::write(
                dir_copia.join("destino.txt"),
                config.to_string_lossy().as_bytes(),
            );
            copia_creada = Some(dir_copia);
        }
    }

    personalizacion::guardar_ajustes(dir_pers, &p.ajustes)?;
    personalizacion::aplicar_personalizacion(config, &p.ajustes)?;
    if let Some(hw) = dir_hw {
        if hardware::detectar_compositor(config).is_some()
            && fs::symlink_metadata(hw).is_ok_and(|m| m.is_dir())
        {
            let _ = hardware::inyectar_hardware(config, hw);
        }
    }
    if let Some(dir_copia) = &copia_creada {
        let _ = crate::instalar::actualizar_hashes_instalados(dir_copia, config);
    }
    marcar_activo_en(dir_base, &p.id);
    Ok((p, copia_creada))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-perf-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ciclo_crear_editar_duplicar_y_eliminar_perfil() {
        let base = tmp("crud");
        let ajustes = AjustesVisuales {
            gaps_in: Some(8),
            redondeo: Some(12),
            ..Default::default()
        };
        let p = crear_perfil_en(
            &base,
            Perfil {
                id: String::new(),
                nombre: "Mi Escritorio".into(),
                descripcion: "Minimal oscuro".into(),
                origen: OrigenPerfil::Creado,
                compositor: "Hyprland".into(),
                fondo: None,
                fondos_monitor: BTreeMap::new(),
                ajustes: ajustes.clone(),
                widgets: vec!["waybar".into()],
                complementos: vec!["bibata".into()],
                activo: false,
                fecha_utc: String::new(),
            },
        )
        .unwrap();
        assert_eq!(p.origen, OrigenPerfil::Creado);
        assert_eq!(listar_perfiles_en(&base).len(), 1);

        let editado = editar_perfil_en(
            &base,
            &p.id,
            "Mi Escritorio v2",
            "Actualizado",
            ajustes,
            vec!["waybar".into(), "conky".into()],
            vec![],
        )
        .unwrap();
        assert_eq!(editado.nombre, "Mi Escritorio v2");
        assert_eq!(editado.widgets.len(), 2);

        let dup = duplicar_perfil_en(&base, &p.id).unwrap();
        assert_ne!(dup.id, p.id);
        assert_eq!(listar_perfiles_en(&base).len(), 2);

        eliminar_perfil_en(&base, &p.id).unwrap();
        assert_eq!(listar_perfiles_en(&base).len(), 1);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn guardar_actual_y_aplicar_respetan_hardware_y_rechazan_traversal() {
        let base = tmp("aplicar");
        let perfiles = base.join("perfiles");
        let cfg = base.join("config");
        let pers = base.join("pers");
        let hw = base.join("hw");
        let copias = base.join("copias");

        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.conf"),
            "monitor = DP-1,2560x1440@165,0x0,1\nbind = SUPER, Q, killactive\n",
        )
        .unwrap();

        let (snap, _) = guardar_actual_en(
            &perfiles,
            &cfg,
            &pers,
            "Snapshot inicial",
            "Antes de cambios",
            (vec![], vec![]),
            false,
        )
        .unwrap();
        assert_eq!(snap.origen, OrigenPerfil::Guardado);
        assert_eq!(snap.compositor, "Hyprland");

        let propio = crear_perfil_en(
            &perfiles,
            Perfil {
                id: String::new(),
                nombre: "Redondeado".into(),
                descripcion: "Test".into(),
                origen: OrigenPerfil::Creado,
                compositor: "Hyprland".into(),
                fondo: None,
                fondos_monitor: BTreeMap::new(),
                ajustes: AjustesVisuales {
                    redondeo: Some(14),
                    ..Default::default()
                },
                widgets: vec![],
                complementos: vec![],
                activo: false,
                fecha_utc: String::new(),
            },
        )
        .unwrap();

        let (_, copia) =
            aplicar_perfil_en(&perfiles, &propio.id, &cfg, &pers, &hw, &copias).unwrap();
        let copia = copia.expect("debe crear copia con manifiesto.json");
        assert!(crate::instalar::es_copia_valida(&copia));
        let txt = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert!(txt.contains("rounding = 14"));
        assert!(
            txt.find(personalizacion::MARCA_INICIO_CONF).unwrap()
                < txt.find(hardware::MARCA_INICIO_CONF).unwrap()
        );
        assert!(cargar_perfil_en(&perfiles, &propio.id).unwrap().activo);

        assert!(cargar_perfil_en(&perfiles, "../escape").is_err());
        assert!(eliminar_perfil_en(&perfiles, "../escape").is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn agrega_widget_y_complemento_sin_duplicados() {
        let base = tmp("add-comp");
        let p = crear_perfil_en(
            &base,
            Perfil {
                id: String::new(),
                nombre: "Diario".into(),
                descripcion: String::new(),
                origen: OrigenPerfil::Creado,
                compositor: "Hyprland".into(),
                fondo: None,
                fondos_monitor: BTreeMap::new(),
                ajustes: AjustesVisuales::default(),
                widgets: vec![],
                complementos: vec![],
                activo: false,
                fecha_utc: String::new(),
            },
        )
        .unwrap();
        agregar_complemento_en(&base, &p.id, "Waybar", true).unwrap();
        agregar_complemento_en(&base, &p.id, "waybar", true).unwrap();
        agregar_complemento_en(&base, &p.id, "Bibata", false).unwrap();
        let rec = cargar_perfil_en(&base, &p.id).unwrap();
        assert_eq!(rec.widgets, vec!["Waybar"]);
        assert_eq!(rec.complementos, vec!["Bibata"]);
        assert!(agregar_complemento_en(&base, "../malo", "Waybar", true).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
