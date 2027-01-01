//! Adaptador de control de ventanas. No confunde GTK/Wayland con el IPC de Hyprland.
use serde::Deserialize;
use std::process::Command;

pub const ESPACIO_MINIMIZADAS: &str = "special:gea-minimizadas";

#[derive(Clone, Debug, Deserialize)]
pub struct Espacio {
    // Los workspaces especiales de Hyprland 0.57.2 no incluyen id.
    pub id: Option<i64>,
    pub name: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Ventana {
    pub address: String,
    pub class: String,
    pub title: String,
    pub pid: u32,
    pub workspace: Espacio,
    #[serde(default)]
    pub fullscreen: i64,
    #[serde(default)]
    pub monitor: Option<i64>,
}
impl Ventana {
    pub fn minimizada(&self) -> bool {
        // El botón − de la barra guarda cada ventana en su propio espacio, `special:gea-<dirección>`.
        self.workspace.name == ESPACIO_MINIMIZADAS
            || self.workspace.name == "special:minimized"
            || self
                .workspace
                .name
                .strip_prefix("special:gea-")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_hexdigit()))
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Accion {
    Minimizar,
    Restaurar,
    Maximizar,
    Cerrar,
}

pub fn disponible() -> bool {
    crate::catalogo::compositor_actual() == Some("Hyprland")
}
fn consulta<T: serde::de::DeserializeOwned>(arg: &str) -> Result<T, String> {
    if !disponible() {
        return Err("Control de ventanas IPC solo disponible en Hyprland 0.57 con Lua".into());
    }
    let r = Command::new("hyprctl")
        .args([arg, "-j"])
        .output()
        .map_err(|e| e.to_string())?;
    if !r.status.success() {
        return Err(String::from_utf8_lossy(&r.stderr).into_owned());
    }
    serde_json::from_slice(&r.stdout).map_err(|e| format!("Respuesta de Hyprland no válida: {e}"))
}
pub fn listar() -> Result<Vec<Ventana>, String> {
    consulta("clients")
}
fn selector(direccion: &str) -> Result<String, String> {
    let hex = direccion
        .strip_prefix("0x")
        .ok_or("Dirección de ventana no válida")?;
    if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Dirección de ventana no válida".into());
    }
    Ok(format!("address:{direccion}"))
}
fn expresion(direccion: &str, accion: Accion, destino: Option<i64>) -> Result<String, String> {
    let s = selector(direccion)?;
    Ok(match accion {
        Accion::Minimizar => format!(
            r#"hl.dsp.window.move({{window="{s}",workspace="{ESPACIO_MINIMIZADAS}",follow=false}})"#
        ),
        Accion::Restaurar => {
            let id = destino
                .filter(|n| *n > 0)
                .ok_or("No hay un workspace normal activo")?;
            format!(r#"hl.dsp.window.move({{window="{s}",workspace={id},follow=false}})"#)
        }
        Accion::Maximizar => format!(
            r#"hl.dsp.window.fullscreen({{window="{s}",action="toggle",mode="maximized"}})"#
        ),
        Accion::Cerrar => format!(r#"hl.dsp.window.close({{window="{s}"}})"#),
    })
}
pub fn ejecutar(direccion: &str, accion: Accion) -> Result<(), String> {
    // Comprobar que sigue existiendo: evita operar sobre una dirección obsoleta en la lista.
    if !listar()?.iter().any(|v| v.address == direccion) {
        return Err("La ventana ya no existe".into());
    }
    let destino = if matches!(accion, Accion::Restaurar) {
        consulta::<Espacio>("activeworkspace")?.id
    } else {
        None
    };
    let expr = expresion(direccion, accion, destino)?;
    let r = Command::new("hyprctl")
        .args(["dispatch", &expr])
        .output()
        .map_err(|e| e.to_string())?;
    let salida = String::from_utf8_lossy(&r.stdout);
    if !r.status.success() || salida.trim() != "ok" {
        return Err(format!(
            "Hyprland: {} {}",
            salida.trim(),
            String::from_utf8_lossy(&r.stderr)
        ));
    }
    Ok(())
}
#[derive(Debug, Deserialize)]
struct Monitor {
    id: i64,
    name: String,
    x: i64,
}
fn destino_horizontal(monitores: &[Monitor], actual: i64, derecha: bool) -> Option<&Monitor> {
    let origen = monitores.iter().find(|m| m.id == actual)?;
    monitores
        .iter()
        .filter(|m| {
            if derecha {
                m.x > origen.x
            } else {
                m.x < origen.x
            }
        })
        .min_by_key(|m| m.x.abs_diff(origen.x))
}
/// Mueve únicamente el cliente elegido al monitor adyacente horizontal, no el workspace entero.
pub fn mover_monitor(direccion: &str, derecha: bool) -> Result<(), String> {
    let v = listar()?
        .into_iter()
        .find(|v| v.address == direccion)
        .ok_or("La ventana ya no existe")?;
    if v.minimizada() {
        return Err("Restaura la ventana antes de moverla".into());
    }
    let actual = v.monitor.ok_or("Monitor no detectado")?;
    let monitores: Vec<Monitor> = consulta("monitors")?;
    let m = destino_horizontal(&monitores, actual, derecha).ok_or("No hay monitor en ese lado")?;
    let nombre = &m.name;
    if nombre.is_empty()
        || !nombre
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err("Nombre de monitor no válido".into());
    }
    let s = selector(direccion)?;
    let expr = format!(r#"hl.dsp.window.move({{window="{s}",monitor="{nombre}",follow=true}})"#);
    let r = Command::new("hyprctl")
        .args(["dispatch", &expr])
        .output()
        .map_err(|e| e.to_string())?;
    if r.status.success() && String::from_utf8_lossy(&r.stdout).trim() == "ok" {
        Ok(())
    } else {
        Err(format!("Hyprland: {}", String::from_utf8_lossy(&r.stderr)))
    }
}
pub fn estado_gea() -> Result<Ventana, String> {
    listar()?
        .into_iter()
        .find(|v| v.pid == std::process::id() && v.class == "io.pilahito.Gea")
        .ok_or_else(|| "No se encontró la ventana de Gea".into())
}
pub fn accion_gea(accion: Accion) -> Result<(), String> {
    ejecutar(&estado_gea()?.address, accion)
}

/// Al volver a lanzar Gea desde un icono fijado, recupera su instancia si estaba oculta.
pub fn restaurar_gea_si_oculta() -> Result<(), String> {
    if let Some(v) = listar()?
        .into_iter()
        .find(|v| v.pid == std::process::id() && v.class == "io.pilahito.Gea" && v.minimizada())
    {
        ejecutar(&v.address, Accion::Restaurar)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconoce_las_minimizadas_con_el_boton_de_la_barra() {
        let v = |ws: &str| Ventana {
            address: "0x1".into(),
            class: "a".into(),
            title: "b".into(),
            pid: 1,
            workspace: Espacio {
                id: None,
                name: ws.into(),
            },
            fullscreen: 0,
            monitor: None,
        };
        assert!(v("special:gea-55878a7797f0").minimizada());
        assert!(v(ESPACIO_MINIMIZADAS).minimizada());
        assert!(!v("special:gea-").minimizada() && !v("special:musica").minimizada());
        assert!(!v("1").minimizada());
    }

    #[test]
    fn acepta_workspace_especial_sin_id_de_hyprland_0572() {
        let v: Vec<Ventana> = serde_json::from_str(r#"[{"address":"0xA","class":"io.pilahito.Gea","title":"Gea","pid":11,"workspace":{"address":"special:gea-minimizadas","type":"special","name":"special:gea-minimizadas"},"fullscreen":0},{"address":"0xB","class":"io.pilahito.Gea","title":"Gea","pid":12,"workspace":{"address":"1","id":1,"type":"normal","name":"1"},"fullscreen":1}]"#).unwrap();
        assert!(v[0].minimizada());
        assert_eq!(v[0].workspace.id, None);
        assert_eq!(v[1].workspace.id, Some(1));
        assert_eq!(v[1].fullscreen, 1);
    }
    #[test]
    fn mueve_a_monitor_adyacente() {
        let m = vec![
            Monitor {
                id: 1,
                name: "DP-1".into(),
                x: 1920,
            },
            Monitor {
                id: 0,
                name: "HDMI-A-1".into(),
                x: 0,
            },
        ];
        assert_eq!(destino_horizontal(&m, 0, true).unwrap().id, 1);
        assert_eq!(destino_horizontal(&m, 1, false).unwrap().id, 0);
        assert!(destino_horizontal(&m, 0, false).is_none());
    }
    #[test]
    fn no_inyecta_lua() {
        assert!(expresion("0x12\"),hl.dsp.exit()", Accion::Cerrar, None).is_err());
    }
    #[test]
    fn minimo_y_retorno() {
        assert_eq!(
            expresion("0xAB", Accion::Minimizar, None).unwrap(),
            r#"hl.dsp.window.move({window="address:0xAB",workspace="special:gea-minimizadas",follow=false})"#
        );
        assert!(expresion("0xAB", Accion::Restaurar, Some(-99)).is_err());
        assert!(expresion("0xAB", Accion::Restaurar, Some(3))
            .unwrap()
            .contains("workspace=3"));
    }
}
