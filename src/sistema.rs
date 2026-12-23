//! Ajustes generales de operación de Gea persistidos en `$XDG_CONFIG_HOME/gea/sistema.json`.

use crate::{biblioteca, rollback, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const ROLLBACK_MIN: u64 = 10;
pub const ROLLBACK_MAX: u64 = 120;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AjustesSistema {
    #[serde(default = "por_defecto_true")]
    pub proteger_hardware: bool,
    #[serde(default = "por_defecto_rollback")]
    pub rollback_segundos: u64,
    #[serde(default = "por_defecto_true")]
    pub pausa_juegos: bool,
    #[serde(default)]
    pub modo_rendimiento_juegos: bool,
}

fn por_defecto_true() -> bool {
    true
}

fn por_defecto_rollback() -> u64 {
    rollback::SEGUNDOS_POR_DEFECTO
}

impl Default for AjustesSistema {
    fn default() -> Self {
        Self {
            proteger_hardware: true,
            rollback_segundos: rollback::SEGUNDOS_POR_DEFECTO,
            pausa_juegos: true,
            modo_rendimiento_juegos: false,
        }
    }
}

impl AjustesSistema {
    /// Asegura que la duración de auto-rollback permanezca en un rango seguro.
    pub fn normalizado(mut self) -> Self {
        self.rollback_segundos = self.rollback_segundos.clamp(ROLLBACK_MIN, ROLLBACK_MAX);
        self
    }
}

fn es_symlink(ruta: &Path) -> bool {
    fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink())
}

pub fn cargar_en(ruta: &Path) -> AjustesSistema {
    if es_symlink(ruta) {
        return AjustesSistema::default();
    }
    fs::read(ruta)
        .ok()
        .and_then(|b| serde_json::from_slice::<AjustesSistema>(&b).ok())
        .map(AjustesSistema::normalizado)
        .unwrap_or_default()
}

pub fn cargar() -> AjustesSistema {
    cargar_en(&rutas::ruta_sistema())
}

pub fn guardar_en(ruta: &Path, ajustes: &AjustesSistema) -> Result<(), String> {
    if es_symlink(ruta) {
        return Err("sistema.json no puede ser un enlace simbólico".into());
    }
    let limpios = ajustes.clone().normalizado();
    biblioteca::guardar_json(ruta, &limpios)
}

pub fn guardar(ajustes: &AjustesSistema) -> Result<(), String> {
    guardar_en(&rutas::ruta_sistema(), ajustes)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir_tmp(nombre: &str) -> std::path::PathBuf {
        let sello = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("gea-sistema-{nombre}-{sello}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn guarda_carga_y_normaliza_segundos() {
        let d = dir_tmp("ok");
        let ruta = d.join("sistema.json");
        let a = AjustesSistema {
            proteger_hardware: false,
            rollback_segundos: 45,
            pausa_juegos: false,
            modo_rendimiento_juegos: true,
        };
        guardar_en(&ruta, &a).unwrap();
        assert_eq!(cargar_en(&ruta), a);

        let bajo = AjustesSistema {
            rollback_segundos: 2,
            ..Default::default()
        };
        guardar_en(&ruta, &bajo).unwrap();
        assert_eq!(cargar_en(&ruta).rollback_segundos, ROLLBACK_MIN);

        let alto = AjustesSistema {
            rollback_segundos: 999,
            ..Default::default()
        };
        guardar_en(&ruta, &alto).unwrap();
        assert_eq!(cargar_en(&ruta).rollback_segundos, ROLLBACK_MAX);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn corrupto_cae_a_defecto_y_rechaza_symlink() {
        let d = dir_tmp("sym");
        let ruta = d.join("sistema.json");
        fs::write(&ruta, b"{corrupto").unwrap();
        assert_eq!(cargar_en(&ruta), AjustesSistema::default());

        let real = d.join("real.json");
        let link = d.join("link.json");
        fs::write(&real, b"{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(guardar_en(&link, &AjustesSistema::default()).is_err());
        assert_eq!(cargar_en(&link), AjustesSistema::default());
        let _ = fs::remove_dir_all(d);
    }
}
