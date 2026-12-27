//! Detector de juegos para cualquier escritorio: usa `hyprctl` si hay Hyprland y, si no,
//! mira la lista de procesos (`/proc`). Si no puede leer nada, responde «hay juego»
//! para no cambiar el escritorio por error.

use std::fs;

/// Patrones de línea de órdenes que indican un juego (Steam/Proton, Wine, gamescope).
const PATRONES: &[&str] = &[
    "steam_app_",
    "gamescope",
    "proton waitforexitandrun",
    ".exe",
];

/// Procesos de Wine/Steam que llevan «.exe» pero no son juegos.
const NO_JUEGO: &[&str] = &[
    "steamwebhelper",
    "wineserver",
    "services.exe",
    "explorer.exe",
    "winedevice.exe",
    "plugplay.exe",
    "rpcss.exe",
    "svchost.exe",
    "steam.exe",
    "start.exe",
    "lsass.exe",
    "microsoftedgeupdate.exe",
    "conhost.exe",
    "tabtip.exe",
    ".sdplugin",
    "opendeck/plugins",
];

pub fn es_linea_de_juego(cmdline: &str) -> bool {
    let l = cmdline.to_lowercase();
    PATRONES.iter().any(|p| l.contains(p)) && !NO_JUEGO.iter().any(|n| l.contains(n))
}

fn hay_juego_en_procesos() -> Result<bool, String> {
    let dir = fs::read_dir("/proc").map_err(|e| e.to_string())?;
    for e in dir.filter_map(Result::ok) {
        if !e
            .file_name()
            .to_string_lossy()
            .chars()
            .all(|c| c.is_ascii_digit())
        {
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

/// Estado del modo rendimiento temporal durante partidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EstadoRendimiento {
    #[default]
    Reposo,
    Activo,
}

/// Transición única a ejecutar para no spammear `hyprctl` en cada ciclo del temporizador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccionRendimiento {
    Nada,
    Activar,
    Restaurar,
}

/// Máquina de estados pura: reposo → juego detectado (activar una vez) → juego cerrado (restaurar una vez).
pub fn paso_rendimiento(
    estado: EstadoRendimiento,
    habilitado: bool,
    hay_juego: bool,
) -> (EstadoRendimiento, AccionRendimiento) {
    match (estado, habilitado && hay_juego) {
        (EstadoRendimiento::Reposo, true) => {
            (EstadoRendimiento::Activo, AccionRendimiento::Activar)
        }
        (EstadoRendimiento::Activo, false) => {
            (EstadoRendimiento::Reposo, AccionRendimiento::Restaurar)
        }
        (actual, _) => (actual, AccionRendimiento::Nada),
    }
}

pub const BATCH_MODO_RENDIMIENTO: &str =
    "keyword animations:enabled 0; keyword decoration:blur:enabled 0; keyword decoration:shadow:enabled 0";

/// Aplica el modo rendimiento temporal en memoria en Hyprland (no toca archivos en disco).
pub fn activar_modo_rendimiento_hyprland() -> Result<(), String> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return Ok(());
    }
    let out = std::process::Command::new("hyprctl")
        .args(["--batch", BATCH_MODO_RENDIMIENTO])
        .output()
        .map_err(|e| format!("hyprctl --batch falló: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "hyprctl --batch salió con error: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Restaura la configuración activa de Hyprland (personalización + hardware) mediante `hyprctl reload`.
pub fn restaurar_modo_rendimiento_hyprland() -> Result<(), String> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return Ok(());
    }
    let out = std::process::Command::new("hyprctl")
        .arg("reload")
        .output()
        .map_err(|e| format!("hyprctl reload falló: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "hyprctl reload salió con error: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn descarta_el_lanzador_de_plugins_de_wine() {
        assert!(!es_linea_de_juego(
            "start.exe /exec Autoclicker -port 57116"
        ));
    }

    #[test]
    fn reconoce_juegos_y_descarta_procesos_de_wine() {
        assert!(es_linea_de_juego(
            "/home/x/steamapps/common/Juego/juego.exe -dx12"
        ));
        assert!(es_linea_de_juego("gamescope -W 2560 -- %command%"));
        assert!(!es_linea_de_juego("C:\\windows\\system32\\services.exe"));
        assert!(!es_linea_de_juego("/usr/bin/firefox"));
        assert!(!es_linea_de_juego("steamwebhelper --type=renderer"));
    }

    #[test]
    fn maquina_de_estados_modo_rendimiento_no_spamea() {
        let e0 = EstadoRendimiento::Reposo;
        // Sin juego o deshabilitado -> no hace nada.
        assert_eq!(
            paso_rendimiento(e0, true, false),
            (e0, AccionRendimiento::Nada)
        );
        assert_eq!(
            paso_rendimiento(e0, false, true),
            (e0, AccionRendimiento::Nada)
        );

        // Juego detectado -> activa una sola vez.
        let (e1, a1) = paso_rendimiento(e0, true, true);
        assert_eq!(
            (e1, a1),
            (EstadoRendimiento::Activo, AccionRendimiento::Activar)
        );

        // Sigue el juego abierto -> no repite `hyprctl`.
        let (e2, a2) = paso_rendimiento(e1, true, true);
        assert_eq!(
            (e2, a2),
            (EstadoRendimiento::Activo, AccionRendimiento::Nada)
        );

        // Juego cerrado -> restaura una sola vez.
        let (e3, a3) = paso_rendimiento(e2, true, false);
        assert_eq!(
            (e3, a3),
            (EstadoRendimiento::Reposo, AccionRendimiento::Restaurar)
        );

        // Reposo estable -> no vuelve a recargar.
        assert_eq!(
            paso_rendimiento(e3, true, false),
            (e3, AccionRendimiento::Nada)
        );

        // Si el usuario desactiva la opción mientras juega -> restaura una vez.
        let (e4, _) = paso_rendimiento(e3, true, true);
        assert_eq!(
            paso_rendimiento(e4, false, true),
            (EstadoRendimiento::Reposo, AccionRendimiento::Restaurar)
        );
    }

    #[test]
    fn plugin_opendeck_no_cuenta_como_juego() {
        assert!(!es_linea_de_juego(
            "Z:\\home\\user\\.config\\opendeck\\plugins\\com.foo.sdPlugin\\Autoclicker.exe"
        ));
    }

    #[test]
    fn servicios_fondo_wine_y_edgeupdate_no_cuentan_como_juego() {
        assert!(!es_linea_de_juego("C:\\windows\\system32\\lsass.exe"));
        assert!(!es_linea_de_juego(
            "C:\\Program Files (x86)\\Microsoft\\EdgeUpdate\\MicrosoftEdgeUpdate.exe /c"
        ));
    }
}
