//! Detector de «hay un juego o pantalla completa»: Gea pausa SOLO el fondo animado
//! (tema, colores y Hyprland se quedan como están).
//!
//! Se basa en los campos que Hyprland 0.57 da en `hyprctl -j clients`
//! (comprobados en este sistema): class, fullscreen, contentType, visible, tags.

use serde_json::Value;
use std::process::Command;

/// Clases que cuentan como juego aunque la ventana no esté a pantalla completa
/// (p. ej. Fortnite corre como `fortniteclient-win64-shipping.exe` en ventana).
pub fn es_clase_de_juego(clase: &str, extras: &[String]) -> bool {
    let c = clase.to_lowercase();
    // Bongo Cat es una mascota: se deja abierta todo el día.
    (c.starts_with("steam_app_") && c != "steam_app_3419430")
        || c == "gamescope"
        // Un lanzador de Wine (Mia Launcher, Epic…) abierto no es estar jugando.
        || (c.ends_with(".exe") && !c.contains("launcher") && c != "explorer.exe")
        || extras.iter().any(|x| c == x.to_lowercase())
}

/// Decide si hay que pausar el fondo animado a partir de la lista de ventanas.
pub fn debe_pausar(clientes: &Value, extras: &[String]) -> bool {
    let Some(lista) = clientes.as_array() else {
        return false;
    };
    lista.iter().any(|w| {
        let visible = w["visible"].as_bool().unwrap_or(false);
        if !visible {
            return false;
        }
        let ws_nombre = w["workspace"]["name"].as_str().unwrap_or("");
        if ws_nombre.starts_with("special:gea-") {
            return false;
        }
        // En Hyprland: 1 = maximizada, 2 = pantalla completa real.
        let pantalla_completa = w["fullscreen"].as_i64().unwrap_or(0) >= 2;
        let contenido_juego = w["contentType"].as_str() == Some("game");
        let clase = w["class"].as_str().unwrap_or("");
        pantalla_completa || contenido_juego || es_clase_de_juego(clase, extras)
    })
}

/// Lee las ventanas de la sesión (solo lectura).
pub fn leer_clientes() -> Result<Value, String> {
    let s = Command::new("hyprctl")
        .args(["-j", "clients"])
        .output()
        .map_err(|e| format!("no se pudo ejecutar hyprctl: {e}"))?;
    if !s.status.success() {
        return Err("hyprctl devolvió error".into());
    }
    serde_json::from_slice(&s.stdout).map_err(|e| e.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn fortnite_en_ventana_pausa() {
        let c = json!([{"class":"fortniteclient-win64-shipping.exe","fullscreen":0,"contentType":"none","visible":true}]);
        assert!(debe_pausar(&c, &[]));
    }

    #[test]
    fn un_lanzador_no_es_un_juego() {
        assert!(!es_clase_de_juego("mia-launcher.exe", &[]));
        assert!(!es_clase_de_juego("EpicGamesLauncher.exe", &[]));
        assert!(es_clase_de_juego("rocketleague.exe", &[]));
    }

    #[test]
    fn navegador_normal_no_pausa() {
        let c =
            json!([{"class":"brave-browser","fullscreen":0,"contentType":"none","visible":true}]);
        assert!(!debe_pausar(&c, &[]));
    }

    #[test]
    fn pantalla_completa_pausa_y_oculto_no() {
        let a = json!([{"class":"mpv","fullscreen":2,"contentType":"video","visible":true}]);
        assert!(debe_pausar(&a, &[]));
        let b =
            json!([{"class":"steam_app_730","fullscreen":0,"contentType":"game","visible":false}]);
        assert!(!debe_pausar(&b, &[]));
    }

    #[test]
    fn maximizado_y_minimizadas_gea_no_pausan() {
        let max_win = json!([{"class":"brave-origin","fullscreen":1,"contentType":"none","visible":true,"workspace":{"name":"2"}}]);
        assert!(!debe_pausar(&max_win, &[]));
        let min_win = json!([{"class":"brave-origin","fullscreen":2,"contentType":"none","visible":true,"workspace":{"name":"special:gea-5606738a4710"}}]);
        assert!(!debe_pausar(&min_win, &[]));
    }

    #[test]
    fn clase_extra_configurable() {
        let c = json!([{"class":"MiJuego","fullscreen":0,"contentType":"none","visible":true}]);
        assert!(!debe_pausar(&c, &[]));
        assert!(debe_pausar(&c, &["mijuego".to_string()]));
    }
}
