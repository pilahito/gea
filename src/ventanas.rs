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
}
impl Ventana {
    pub fn minimizada(&self) -> bool {
        self.workspace.name == ESPACIO_MINIMIZADAS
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
    fn acepta_workspace_especial_sin_id_de_hyprland_0572() {
        let v: Vec<Ventana> = serde_json::from_str(r#"[{"address":"0xA","class":"io.pilahito.Gea","title":"Gea","pid":11,"workspace":{"address":"special:gea-minimizadas","type":"special","name":"special:gea-minimizadas"},"fullscreen":0},{"address":"0xB","class":"io.pilahito.Gea","title":"Gea","pid":12,"workspace":{"address":"1","id":1,"type":"normal","name":"1"},"fullscreen":1}]"#).unwrap();
        assert!(v[0].minimizada());
        assert_eq!(v[0].workspace.id,None);
        assert_eq!(v[1].workspace.id,Some(1));
        assert_eq!(v[1].fullscreen,1);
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
