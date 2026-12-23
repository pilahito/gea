//! Capas acoplables (widgets, docks, temas, iconos, cursores y fondos) independientes del
//! escritorio completo. Permiten activarse/desactivarse o asociarse a perfiles propios sin
//! reemplazar la configuración principal del compositor.

use crate::{biblioteca, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoCapa {
    Widget,
    Dock,
    TemaGtk,
    Iconos,
    Cursores,
    Fondo,
}

impl TipoCapa {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Widget => "Widget",
            Self::Dock => "Dock / Barra",
            Self::TemaGtk => "Tema GTK",
            Self::Iconos => "Iconos",
            Self::Cursores => "Cursores",
            Self::Fondo => "Fondo",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Capa {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoCapa,
    pub url: String,
    #[serde(default)]
    pub activa: bool,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistroCapas {
    #[serde(default)]
    pub capas: Vec<Capa>,
}

pub fn ruta_capas() -> PathBuf {
    rutas::ruta_capas()
}

pub fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && !id.contains("..")
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}

pub fn cargar_en(ruta: &Path) -> Result<RegistroCapas, String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("capas.json no puede ser un enlace simbólico".into());
    }
    if !ruta.exists() {
        return Ok(RegistroCapas::default());
    }
    let bytes = fs::read(ruta).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("capas.json ilegible: {e}"))
}

pub fn guardar_en(ruta: &Path, reg: &RegistroCapas) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("capas.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(ruta, reg)
}

pub fn agregar_en(ruta: &Path, capa: Capa) -> Result<(), String> {
    if !id_valido(&capa.id) {
        return Err(format!("identificador de capa no válido: {}", capa.id));
    }
    if !capa.url.is_empty() && !capa.url.starts_with("https://") {
        return Err("la URL de la capa debe ser HTTPS".into());
    }
    let mut reg = cargar_en(ruta)?;
    if let Some(existente) = reg.capas.iter_mut().find(|c| c.id == capa.id) {
        existente.activa |= capa.activa;
        existente.nombre = capa.nombre;
    } else {
        reg.capas.push(capa);
    }
    guardar_en(ruta, &reg)
}

pub fn alternar_en(ruta: &Path, id: &str) -> Result<bool, String> {
    let mut reg = cargar_en(ruta)?;
    let capa = reg
        .capas
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("capa no encontrada: {id}"))?;
    capa.activa = !capa.activa;
    let estado = capa.activa;
    guardar_en(ruta, &reg)?;
    Ok(estado)
}

pub fn quitar_en(ruta: &Path, id: &str) -> Result<(), String> {
    let mut reg = cargar_en(ruta)?;
    reg.capas.retain(|c| c.id != id);
    guardar_en(ruta, &reg)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn agrega_alterna_y_quita_capas_sin_tocar_compositor() {
        let base = std::env::temp_dir().join(format!("gea-capas-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let ruta = base.join("capas.json");

        agregar_en(
            &ruta,
            Capa {
                id: "waybar-demo".into(),
                nombre: "Waybar Demo".into(),
                tipo: TipoCapa::Dock,
                url: "https://github.com/u/waybar-demo".into(),
                activa: true,
            },
        )
        .unwrap();
        assert_eq!(cargar_en(&ruta).unwrap().capas.len(), 1);
        assert!(!alternar_en(&ruta, "waybar-demo").unwrap());
        assert!(alternar_en(&ruta, "waybar-demo").unwrap());
        quitar_en(&ruta, "waybar-demo").unwrap();
        assert!(cargar_en(&ruta).unwrap().capas.is_empty());

        assert!(agregar_en(
            &ruta,
            Capa {
                id: "../mal".into(),
                nombre: "Mal".into(),
                tipo: TipoCapa::Widget,
                url: String::new(),
                activa: false,
            }
        )
        .is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
