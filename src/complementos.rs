//! Adaptadores de paquetes de personalización en directorios de usuario.
//! No cambia el tema activo ni ejecuta scripts; evita confundir una colección con un paquete.
use crate::instalar::{Paso, Plan};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clase {
    Tema,
    Iconos,
    Cursores,
    Fuentes,
    GnomeExtension,
    PlasmaWidget,
}
impl Clase {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Tema => "Tema GTK",
            Self::Iconos => "Iconos",
            Self::Cursores => "Cursores",
            Self::Fuentes => "Fuentes tipográficas",
            Self::GnomeExtension => "Extensión GNOME",
            Self::PlasmaWidget => "Widget KDE Plasma",
        }
    }
}
fn real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}
fn archivo(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}
fn metadata(p: &Path) -> Option<serde_json::Value> {
    let f = p.join("metadata.json");
    if !archivo(&f) || fs::metadata(&f).ok()?.len() > 128 * 1024 {
        return None;
    }
    serde_json::from_slice(&fs::read(f).ok()?).ok()
}
fn id_seguro(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 150
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'@'))
}
fn gnome_id(p: &Path) -> Option<String> {
    let m = metadata(p)?;
    let id = m["uuid"].as_str()?;
    let (a, b) = id.split_once('@')?;
    if !id_seguro(id)
        || a.is_empty()
        || b.is_empty()
        || b.contains('@')
        || !archivo(&p.join("extension.js"))
        || !m["shell-version"].is_array()
    {
        return None;
    }
    Some(id.to_owned())
}
fn plasma_id(p: &Path) -> Option<String> {
    let m = metadata(p)?;
    let id = m["KPlugin"]["Id"].as_str()?;
    if !id_seguro(id)
        || m["KPackageStructure"].as_str() != Some("Plasma/Applet")
        || !archivo(&p.join("contents/ui/main.qml"))
    {
        return None;
    }
    Some(id.to_owned())
}
fn paquete_fuentes(p: &Path) -> bool {
    // Conservador: carpeta que solo tiene fuentes, documentación y licencia.
    let Ok(rd) = fs::read_dir(p) else {
        return false;
    };
    let mut fuentes = 0usize;
    for e in rd.take(1025) {
        let Ok(e) = e else { return false };
        let Ok(t) = e.file_type() else { return false };
        if e.file_name() == ".git" {
            continue;
        }
        if !t.is_file() {
            return false;
        }
        let n = e.file_name().to_string_lossy().to_lowercase();
        if n.ends_with(".ttf") || n.ends_with(".otf") {
            fuentes += 1;
        } else if !n.starts_with("license")
            && !n.starts_with("copying")
            && !n.starts_with("readme")
            && !n.ends_with(".txt")
            && !n.ends_with(".md")
        {
            return false;
        }
        if fuentes > 1000 {
            return false;
        }
    }
    fuentes > 0
}
fn clase(p: &Path) -> Option<Clase> {
    if gnome_id(p).is_some() {
        return Some(Clase::GnomeExtension);
    }
    if plasma_id(p).is_some() {
        return Some(Clase::PlasmaWidget);
    }
    if archivo(&p.join("gtk-3.0/gtk.css")) || archivo(&p.join("gtk-4.0/gtk.css")) {
        return Some(Clase::Tema);
    }
    let index = p.join("index.theme");
    if archivo(&index) && fs::metadata(&index).is_ok_and(|m| m.len() <= 128 * 1024) {
        let t = fs::read_to_string(index).ok()?;
        if t.contains("[Icon Theme]") {
            return Some(if real(&p.join("cursors")) {
                Clase::Cursores
            } else {
                Clase::Iconos
            });
        }
    }
    if paquete_fuentes(p) {
        return Some(Clase::Fuentes);
    }
    None
}
pub fn detectar(repo: &Path) -> Vec<(PathBuf, Clase)> {
    let mut pendientes = vec![(repo.to_path_buf(), 0)];
    let mut r = vec![];
    let mut vistos = 0;
    while let Some((p, d)) = pendientes.pop() {
        if !real(&p) {
            continue;
        }
        vistos += 1;
        if vistos > 3000 {
            break;
        }
        if let Some(c) = clase(&p) {
            r.push((p, c));
            continue;
        }
        if d >= 4 {
            continue;
        }
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.filter_map(Result::ok) {
                if e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != ".git" {
                    pendientes.push((e.path(), d + 1));
                }
            }
        }
    }
    r.sort_by(|a, b| a.0.cmp(&b.0));
    r
}
pub fn datos_usuario() -> Result<PathBuf, String> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or("Sin directorio de datos de usuario".into())
}
fn programa(n: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|p| p.join(n).is_file()))
}
pub fn planificar(repo: &Path, datos: &Path) -> Result<Plan, String> {
    if crate::componentes::es_chezmoi(repo) {
        return Err("Materializa y revisa las plantillas Chezmoi antes de instalar.".into());
    }
    let opciones = detectar(repo);
    if opciones.len() != 1 {
        if opciones.iter().any(|(_, c)| *c == Clase::Cursores) {
            return Err(crate::idioma::dos(
                "Este proyecto trae varios cursores: elige el tuyo en Personalizar → Cursores",
                "This project has several cursors: pick yours in Customize → Cursors",
            )
            .into());
        }
        return Err(if opciones.is_empty() {
            "No se reconoció un tema, fuentes, iconos, cursores o complemento compatible".into()
        } else {
            "El repositorio contiene varios complementos; revisa cada carpeta por separado".into()
        });
    }
    let (origen, c) = &opciones[0];
    let nombre = match c {
        Clase::GnomeExtension => gnome_id(origen),
        Clase::PlasmaWidget => plasma_id(origen),
        _ => origen
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned),
    }
    .ok_or("Nombre de complemento no válido")?;
    let carpeta = match c {
        Clase::Tema => "themes",
        Clase::Iconos | Clase::Cursores => "icons",
        Clase::Fuentes => "fonts",
        Clase::GnomeExtension => "gnome-shell/extensions",
        Clase::PlasmaWidget => "plasma/plasmoids",
    };
    let destino = datos.join(carpeta).join(nombre);
    // Los plugins contienen código. No se reemplaza una extensión que pudiera estar activa.
    if matches!(c, Clase::GnomeExtension | Clase::PlasmaWidget)
        && fs::symlink_metadata(&destino).is_ok()
    {
        return Err("El complemento ejecutable ya existe. Desactívalo y gestiona su actualización con su escritorio.".into());
    }
    // GNOME y Plasma pueden ejecutar plugins al recargar; la instalación solo se permite
    // con sesión compatible detectada y nunca activa el widget o extensión.
    let mut sesiones_faltan = vec![];
    if *c == Clase::GnomeExtension && !programa("gnome-shell") {
        sesiones_faltan.push("GNOME");
    }
    if *c == Clase::PlasmaWidget && !programa("plasmashell") {
        sesiones_faltan.push("KDE Plasma");
    }
    if *c == Clase::GnomeExtension && sesiones_faltan.is_empty() {
        let m = metadata(origen).ok_or("Metadatos GNOME ilegibles")?;
        let v = std::process::Command::new("gnome-shell")
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok());
        let compatible = v
            .as_deref()
            .and_then(|s| s.split_whitespace().last())
            .and_then(|v| {
                let mayor = v.split('.').next()?;
                Some(
                    m["shell-version"]
                        .as_array()?
                        .iter()
                        .any(|a| a.as_str().is_some_and(|s| s == v || s == mayor)),
                )
            })
            .unwrap_or(false);
        if !compatible {
            sesiones_faltan.push("Versión GNOME compatible no verificada");
        }
    }
    Ok(Plan {
        plataformas: vec![],
        raiz_config: origen.clone(),
        pasos: vec![Paso {
            origen: origen.clone(),
            reemplaza: fs::symlink_metadata(&destino).is_ok(),
            destino,
        }],
        sesiones_faltan,
        dudosas: vec![],
        de_sistema: vec![],
        motores: vec![],
        motores_faltan: vec![],
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconoce_tema_sin_ejecutarlo() {
        let p = std::env::temp_dir().join(format!("gea-tema-{}", std::process::id()));
        let repo = p.join("repo/tema");
        fs::create_dir_all(repo.join("gtk-4.0")).unwrap();
        fs::write(repo.join("gtk-4.0/gtk.css"), "/* tema */").unwrap();
        let datos = p.join("datos");
        let plan = planificar(&p.join("repo"), &datos).unwrap();
        assert_eq!(plan.pasos[0].destino, datos.join("themes/tema"));
        assert!(!datos.exists());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn paquetes_gnome_plasma_y_fuentes() {
        let p = std::env::temp_dir().join(format!("gea-plugins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        let g = p.join("gnome");
        let k = p.join("plasma");
        let f = p.join("fonts");
        fs::create_dir_all(&g).unwrap();
        fs::create_dir_all(k.join("contents/ui")).unwrap();
        fs::create_dir_all(&f).unwrap();
        fs::write(
            g.join("metadata.json"),
            r#"{"uuid":"widget@example.org","shell-version":["48"]}"#,
        )
        .unwrap();
        fs::write(g.join("extension.js"), "// no se ejecuta").unwrap();
        fs::write(
            k.join("metadata.json"),
            r#"{"KPlugin":{"Id":"org.example.widget"},"KPackageStructure":"Plasma/Applet"}"#,
        )
        .unwrap();
        fs::write(k.join("contents/ui/main.qml"), "// ejemplo").unwrap();
        fs::write(f.join("demo.ttf"), "fixture").unwrap();
        let data = p.join("datos");
        assert_eq!(
            planificar(&g, &data).unwrap().pasos[0].destino,
            data.join("gnome-shell/extensions/widget@example.org")
        );
        assert_eq!(
            planificar(&k, &data).unwrap().pasos[0].destino,
            data.join("plasma/plasmoids/org.example.widget")
        );
        assert_eq!(
            planificar(&f, &data).unwrap().pasos[0].destino,
            data.join("fonts/fonts")
        );
        fs::write(
            g.join("metadata.json"),
            r#"{"uuid":"../bad@example.org","shell-version":["48"]}"#,
        )
        .unwrap();
        assert!(planificar(&g, &data).is_err());
        assert!(!data.exists());
        fs::remove_dir_all(p).unwrap();
    }
}
