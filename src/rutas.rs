//! Rutas XDG de Gea: separa configuración, datos persistentes y caché.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

fn dir_xdg(var: &str, respaldo_home: &str) -> PathBuf {
    dir_xdg_desde(
        std::env::var_os(var).as_deref(),
        std::env::var_os("HOME").as_deref(),
        respaldo_home,
    )
}

fn dir_xdg_desde(xdg: Option<&OsStr>, home: Option<&OsStr>, respaldo_home: &str) -> PathBuf {
    if let Some(v) = xdg {
        let p = Path::new(v);
        if !v.is_empty() && p.is_absolute() {
            return p.join("gea");
        }
    }
    home.map(|h| Path::new(h).join(respaldo_home).join("gea"))
        .unwrap_or_else(|| PathBuf::from("gea"))
}

/// Configuración de usuario (`$XDG_CONFIG_HOME/gea` o `~/.config/gea`).
pub fn dir_config() -> PathBuf {
    dir_xdg("XDG_CONFIG_HOME", ".config")
}

/// Datos persistentes (`$XDG_DATA_HOME/gea` o `~/.local/share/gea`).
pub fn dir_datos() -> PathBuf {
    dir_xdg("XDG_DATA_HOME", ".local/share")
}

/// Caché descartable (`$XDG_CACHE_HOME/gea` o `~/.cache/gea`).
pub fn dir_cache() -> PathBuf {
    dir_xdg("XDG_CACHE_HOME", ".cache")
}

/// Carpeta de perfiles de hardware (`$XDG_CONFIG_HOME/gea/hardware`).
pub fn dir_hardware() -> PathBuf {
    dir_config().join("hardware")
}

/// Carpeta de ajustes de personalización visual (`$XDG_CONFIG_HOME/gea/personalizacion`).
pub fn dir_personalizacion() -> PathBuf {
    dir_config().join("personalizacion")
}

/// Carpeta de capturas en caché (`$XDG_CACHE_HOME/gea/previews`).
pub fn dir_previews() -> PathBuf {
    dir_cache().join("previews")
}

/// Carpeta de perfiles propios y guardados (`$XDG_DATA_HOME/gea/perfiles`).
pub fn dir_perfiles() -> PathBuf {
    dir_datos().join("perfiles")
}

/// Carpeta compartida de modelos de IA local (`.gguf` y descargas `.part`).
pub fn dir_modelos() -> PathBuf {
    dir_datos().join("models")
}

/// Ruta de capas acoplables (widgets/docks/temas/fondos) en configuración.
pub fn ruta_capas() -> PathBuf {
    dir_config().join("capas.json")
}

/// Ruta de ajustes generales de sistema en configuración.
pub fn ruta_sistema() -> PathBuf {
    dir_config().join("sistema.json")
}

/// Ruta de estado pendiente de auto-rollback (`$XDG_DATA_HOME/gea/pending.json`).
pub fn ruta_pending() -> PathBuf {
    dir_datos().join("pending.json")
}

/// Ruta del historial persistente de `r/unixporn` (`$XDG_DATA_HOME/gea/unixporn_history.json`).
pub fn ruta_unixporn_historial() -> PathBuf {
    dir_datos().join("unixporn_history.json")
}

/// Ruta de configuración del motor de fondos (`$XDG_CONFIG_HOME/gea/fondos.json`).
pub fn ruta_fondos() -> PathBuf {
    dir_config().join("fondos.json")
}

/// Ruta actual de `apariencia.json` en configuración.
pub fn ruta_apariencia() -> PathBuf {
    dir_config().join("apariencia.json")
}

/// Ruta heredada de `apariencia.json` en datos (solo fallback de lectura).
pub fn ruta_apariencia_legado() -> PathBuf {
    dir_datos().join("apariencia.json")
}

/// Lee `actual` si existe como archivo; si no, intenta `legado`.
pub fn leer_con_fallback(actual: &Path, legado: &Path) -> Option<Vec<u8>> {
    if actual.is_file() {
        std::fs::read(actual).ok()
    } else if legado.is_file() {
        std::fs::read(legado).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn respeta_xdg_absoluto_y_usa_home_si_falta_o_es_relativo() {
        assert_eq!(
            dir_xdg_desde(
                Some(OsStr::new("/tmp/xdg-cfg")),
                Some(OsStr::new("/home/u")),
                ".config"
            ),
            PathBuf::from("/tmp/xdg-cfg/gea")
        );
        assert_eq!(
            dir_xdg_desde(None, Some(OsStr::new("/home/u")), ".local/share"),
            PathBuf::from("/home/u/.local/share/gea")
        );
        assert_eq!(
            dir_xdg_desde(
                Some(OsStr::new("relativo")),
                Some(OsStr::new("/home/u")),
                ".cache"
            ),
            PathBuf::from("/home/u/.cache/gea")
        );
        assert_eq!(
            dir_xdg_desde(Some(OsStr::new("")), Some(OsStr::new("/home/u")), ".config"),
            PathBuf::from("/home/u/.config/gea")
        );
    }

    #[test]
    fn apariencia_usa_config_con_fallback_en_datos() {
        let base = std::env::temp_dir().join(format!("gea-rutas-test-{}", std::process::id()));
        let cfg = base.join("cfg/gea/apariencia.json");
        let dat = base.join("dat/gea/apariencia.json");
        std::fs::create_dir_all(dat.parent().unwrap()).unwrap();
        std::fs::write(&dat, r#"{"tema":3}"#).unwrap();
        assert_eq!(
            leer_con_fallback(&cfg, &dat).as_deref(),
            Some(br#"{"tema":3}"#.as_slice())
        );
        std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        std::fs::write(&cfg, r#"{"tema":5}"#).unwrap();
        assert_eq!(
            leer_con_fallback(&cfg, &dat).as_deref(),
            Some(br#"{"tema":5}"#.as_slice())
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
