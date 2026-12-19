//! Instalación por usuario de temas GTK e iconos/cursores con marcadores explícitos.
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
}
impl Clase {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Tema => "Tema GTK",
            Self::Iconos => "Iconos",
            Self::Cursores => "Cursores",
        }
    }
}
fn real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}
fn archivo(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}
fn clase(p: &Path) -> Option<Clase> {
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
pub fn planificar(repo: &Path, datos: &Path) -> Result<Plan, String> {
    let opciones = detectar(repo);
    if opciones.len() != 1 {
        return Err(if opciones.is_empty() {
            "No se reconoció un tema GTK o paquete de iconos/cursores".into()
        } else {
            "El repositorio contiene varios complementos; revisa cada carpeta por separado".into()
        });
    }
    let (origen, c) = &opciones[0];
    let nombre = origen
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Nombre de complemento no válido")?;
    let destino = datos
        .join(if *c == Clase::Tema { "themes" } else { "icons" })
        .join(nombre);
    Ok(Plan {
        plataformas: vec![],
        raiz_config: origen.clone(),
        pasos: vec![Paso {
            origen: origen.clone(),
            reemplaza: fs::symlink_metadata(&destino).is_ok(),
            destino,
        }],
        sesiones_faltan: vec![],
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
}
