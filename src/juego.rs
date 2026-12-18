//! Detector de juegos para cualquier escritorio: usa `hyprctl` si hay Hyprland y, si no,
//! mira la lista de procesos (`/proc`). Si no puede leer nada, responde «hay juego»
//! para no cambiar el escritorio por error.

use std::fs;

/// Patrones de línea de órdenes que indican un juego (Steam/Proton, Wine, gamescope).
const PATRONES: &[&str] = &["steam_app_", "gamescope", "proton waitforexitandrun", ".exe"];

/// Procesos de Wine/Steam que llevan «.exe» pero no son juegos.
const NO_JUEGO: &[&str] = &["steamwebhelper", "wineserver", "services.exe", "explorer.exe",
    "winedevice.exe", "plugplay.exe", "rpcss.exe", "svchost.exe", "steam.exe", "start.exe"];

pub fn es_linea_de_juego(cmdline: &str) -> bool {
    let l = cmdline.to_lowercase();
    PATRONES.iter().any(|p| l.contains(p)) && !NO_JUEGO.iter().any(|n| l.contains(n))
}

fn hay_juego_en_procesos() -> Result<bool, String> {
    let dir = fs::read_dir("/proc").map_err(|e| e.to_string())?;
    for e in dir.filter_map(Result::ok) {
        if !e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Ok(bytes) = fs::read(e.path().join("cmdline")) {
            let linea = String::from_utf8_lossy(&bytes).replace('\0', " ");
            if es_linea_de_juego(&linea) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// true = hay juego (o no se pudo saber).
pub fn hay_juego() -> bool {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Ok(c) = crate::pausa::leer_clientes() {
            if crate::pausa::debe_pausar(&c, &[]) {
                return true;
            }
        }
    }
    hay_juego_en_procesos().unwrap_or(true)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn descarta_el_lanzador_de_plugins_de_wine() {
        assert!(!es_linea_de_juego("start.exe /exec Autoclicker -port 57116"));
    }

    #[test]
    fn reconoce_juegos_y_descarta_procesos_de_wine() {
        assert!(es_linea_de_juego("/home/x/steamapps/common/Juego/juego.exe -dx12"));
        assert!(es_linea_de_juego("gamescope -W 2560 -- %command%"));
        assert!(!es_linea_de_juego("C:\\windows\\system32\\services.exe"));
        assert!(!es_linea_de_juego("/usr/bin/firefox"));
        assert!(!es_linea_de_juego("steamwebhelper --type=renderer"));
    }
}
