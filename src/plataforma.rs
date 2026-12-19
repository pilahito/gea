//! Plataformas de escritorio que Gea reconoce en un repositorio de dotfiles.
//!
//! Gea NO convierte la configuración entre compositores (cada uno tiene su lenguaje). Hace tres
//! cosas verificables: detecta para qué plataforma es el repositorio, comprueba si esa sesión
//! está instalada en el sistema y, si no, lo marca para instalarla aparte («Escritorio completo»).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// (nombre, carpeta de configuración, archivo marcador, nombre del .desktop de la sesión)
pub const PLATAFORMAS: &[(&str, &str, &str, &str)] = &[
    ("Hyprland", "hypr", "hyprland.lua", "hyprland"),
    ("Hyprland", "hypr", "hyprland.conf", "hyprland"),
    ("Sway", "sway", "config", "sway"),
    ("Niri", "niri", "config.kdl", "niri"),
    ("river", "river", "init", "river"),
    ("i3", "i3", "config", "i3"),
    ("bspwm", "bspwm", "bspwmrc", "bspwm"),
    ("awesome", "awesome", "rc.lua", "awesome"),
    ("Qtile", "qtile", "config.py", "qtile"),
    ("Openbox", "openbox", "rc.xml", "openbox"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detectada {
    pub nombre: &'static str,
    pub carpeta: PathBuf,
}

/// Busca carpetas de configuración conocidas (máx. 5 niveles, sin entrar en `.git`).
pub fn detectar_plataformas(raiz: &Path) -> Vec<Detectada> {
    let mut halladas: Vec<Detectada> = Vec::new();
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(raiz.to_path_buf(), 0)]);
    while let Some((dir, prof)) = cola.pop_front() {
        let nombre_dir = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        for (nombre, carpeta, marcador, _) in PLATAFORMAS {
            if nombre_dir == *carpeta
                && dir.join(marcador).is_file()
                && !halladas.iter().any(|h| h.nombre == *nombre && h.carpeta == dir)
            {
                halladas.push(Detectada { nombre, carpeta: dir.clone() });
            }
        }
        if prof >= 5 {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut subs: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) && p.file_name().is_some_and(|n| n != ".git"))
            .collect();
        subs.sort();
        cola.extend(subs.into_iter().map(|s| (s, prof + 1)));
    }
    halladas
}

/// ¿Está instalada la sesión en este sistema? Mira los `.desktop` estándar de sesiones.
pub fn sesion_instalada(nombre: &str) -> bool {
    let Some((_, _, _, escritorio)) = PLATAFORMAS.iter().find(|p| p.0 == nombre) else {
        return false;
    };
    ["/usr/share/wayland-sessions", "/usr/share/xsessions"]
        .iter()
        .any(|d| Path::new(d).join(format!("{escritorio}.desktop")).is_file())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs;

    #[test]
    fn detecta_varias_plataformas_en_un_mismo_repositorio() {
        let base = std::env::temp_dir().join(format!("gea-plat-{}", std::process::id()));
        for (d, f) in [("dot/.config/sway", "config"), ("dot/.config/niri", "config.kdl"), ("dot/.config/hypr", "hyprland.lua"), ("dot/.config/otra", "config")] {
            fs::create_dir_all(base.join(d)).unwrap();
            fs::write(base.join(d).join(f), "x").unwrap();
        }
        let r = detectar_plataformas(&base);
        let nombres: Vec<&str> = r.iter().map(|d| d.nombre).collect();
        assert!(nombres.contains(&"Sway") && nombres.contains(&"Niri") && nombres.contains(&"Hyprland"));
        assert_eq!(r.len(), 3); // «otra» no es una plataforma conocida
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn plataforma_desconocida_no_figura_como_instalada() {
        assert!(!sesion_instalada("NoExisteEsteEscritorio"));
    }
}
