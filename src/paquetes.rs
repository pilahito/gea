//! Instalación asistida de aplicaciones mediante el gestor Flatpak existente.
//! Sin sudo, sin añadir remotos y sin ejecutar el programa instalado.
use crate::{origen, proveedores};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct PlanFlatpak {
    pub id: String,
    pub referencia: String,
    pub metadatos: String,
}
pub fn id_flathub(url: &str) -> Option<&str> {
    if origen::host_https(url) != Some("flathub.org") {
        return None;
    }
    let id = url
        .strip_prefix("https://flathub.org/apps/")?
        .trim_end_matches('/');
    proveedores::appid_valido(id).then_some(id)
}
fn remoto_oficial(s: &str) -> bool {
    s.lines().any(|l| {
        let mut f = l.split_whitespace();
        f.next() == Some("flathub")
            && matches!(
                f.next(),
                Some(
                    "https://dl.flathub.org/repo/"
                        | "https://dl.flathub.org/repo"
                        | "https://flathub.org/repo/"
                        | "https://flathub.org/repo"
                )
            )
    })
}
fn referencia_valida(id: &str, r: &str) -> bool {
    let p: Vec<_> = r.split('/').collect();
    p.len() == 4
        && p[0] == "app"
        && p[1] == id
        && p[2..].iter().all(|s| {
            !s.is_empty()
                && *s != ".."
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        })
}
fn ejecutar(args: &[&str], limite: bool) -> Result<String, String> {
    let mut c = if limite {
        let mut c = Command::new("timeout");
        c.args(["45s", "flatpak"]);
        c
    } else {
        Command::new("flatpak")
    };
    let o = c
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("Flatpak no está disponible: {e}"))?;
    if !o.status.success() {
        return Err(format!(
            "Flatpak: {}",
            String::from_utf8_lossy(&o.stderr)
                .chars()
                .take(1000)
                .collect::<String>()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn comprobar_remoto() -> Result<(), String> {
    let listado = ejecutar(&["remotes", "--user", "--columns=name,url"], true)?;
    if !remoto_oficial(&listado) {
        return Err("No se detectó el remoto de usuario flathub en su URL oficial. Configúralo con Flatpak antes de instalar.".into());
    }
    Ok(())
}
pub fn revisar(url: &str) -> Result<PlanFlatpak, String> {
    let id = id_flathub(url).ok_or("Enlace de aplicación Flathub inválido")?;
    comprobar_remoto()?;
    let ref_busqueda = format!("app/{id}");
    let referencia = ejecutar(
        &[
            "remote-info",
            "--user",
            "--show-ref",
            "flathub",
            &ref_busqueda,
        ],
        true,
    )?
    .trim()
    .to_owned();
    if !referencia_valida(id, &referencia) {
        return Err("No se pudo identificar una referencia de aplicación única".into());
    }
    if ejecutar(&["info", "--user", "--show-ref", &referencia], true).is_ok()
        || ejecutar(&["info", "--system", "--show-ref", &referencia], true).is_ok()
    {
        return Err("Esta aplicación ya está instalada. No se modificará ni actualizará desde este diálogo.".into());
    }
    let m = ejecutar(
        &[
            "remote-info",
            "--user",
            "--show-metadata",
            "flathub",
            &referencia,
        ],
        true,
    )?;
    if m.len() > 256 * 1024 || !m.contains("[Application]") {
        return Err("No se recibieron metadatos válidos de la aplicación".into());
    }
    Ok(PlanFlatpak {
        id: id.into(),
        referencia,
        metadatos: m,
    })
}
/// Revalida el remoto, el ref y los metadatos tras el diálogo para detectar cambios.
pub fn instalar(p: &PlanFlatpak) -> Result<String, String> {
    if !proveedores::appid_valido(&p.id) || !referencia_valida(&p.id, &p.referencia) {
        return Err("Plan de aplicación inválido".into());
    }
    if crate::juego::hay_juego() {
        return Err("Hay un juego abierto: inténtalo después".into());
    }
    let actual = revisar(&format!("https://flathub.org/apps/{}", p.id))?;
    if actual.referencia != p.referencia || actual.metadatos != p.metadatos {
        return Err("Los permisos o la referencia cambiaron. Reabre la revisión.".into());
    }
    ejecutar(
        &[
            "install",
            "--user",
            "--noninteractive",
            "--assumeyes",
            "flathub",
            &p.referencia,
        ],
        false,
    )?;
    ejecutar(&["info", "--user", "--show-ref", &p.referencia], true)?;
    Ok(format!(
        "{} instalada para tu usuario; no se ha iniciado.",
        p.id
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valida_origen_e_identidad() {
        assert_eq!(
            id_flathub("https://flathub.org/apps/org.example.App"),
            Some("org.example.App")
        );
        assert!(id_flathub("https://evil.org/apps/org.example.App").is_none());
        assert!(id_flathub("https://flathub.org/apps/../../etc").is_none());
        assert!(referencia_valida(
            "org.example.App",
            "app/org.example.App/x86_64/stable"
        ));
        assert!(!referencia_valida(
            "org.example.App",
            "runtime/org.example.App/x86_64/stable"
        ));
        assert!(!referencia_valida(
            "org.example.App",
            "app/org.example.Other/x86_64/stable"
        ));
        assert!(remoto_oficial("flathub\thttps://dl.flathub.org/repo/"));
        assert!(!remoto_oficial("flathub\thttps://evil.org/repo/"));
    }
}
