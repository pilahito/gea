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
    ("Umbriel", "umbriel", "config.toml", "umbriel"),
    ("river", "river", "init", "river"),
    ("i3", "i3", "config", "i3"),
    ("bspwm", "bspwm", "bspwmrc", "bspwm"),
    ("awesome", "awesome", "rc.lua", "awesome"),
    ("Qtile", "qtile", "config.py", "qtile"),
    ("Openbox", "openbox", "rc.xml", "openbox"),
    ("labwc", "labwc", "rc.xml", "labwc"),
    ("Wayfire", "wayfire", "wayfire.ini", "wayfire"),
    (
        "Xfce",
        "xfce4",
        "xfconf/xfce-perchannel-xml/xfce4-panel.xml",
        "xfce",
    ),
    ("LXQt", "lxqt", "session.conf", "lxqt"),
    ("LXQt", "lxqt", "panel.conf", "lxqt"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detectada {
    pub nombre: &'static str,
    pub carpeta: PathBuf,
}

/// Archivos singulares que no se deben tratar como un directorio completo.
pub const ARCHIVOS_CONFIG: &[(&str, &str)] = &[
    ("Wayfire", "wayfire.ini"),
    ("KDE Plasma", "kdeglobals"),
    ("KDE Plasma", "kwinrc"),
    ("KDE Plasma", "plasmarc"),
    ("KDE Plasma", "plasma-org.kde.plasma.desktop-appletsrc"),
    ("KDE Plasma", "kglobalshortcutsrc"),
];
pub fn archivo_config(n: &str) -> bool {
    ARCHIVOS_CONFIG.iter().any(|(_, f)| *f == n) || matches!(n, "starship.toml" | "alacritty.toml")
}
fn archivo_real(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}
/// Busca carpetas de configuración conocidas (máx. 5 niveles, sin entrar en `.git`).
pub fn detectar_plataformas(raiz: &Path) -> Vec<Detectada> {
    let mut halladas: Vec<Detectada> = Vec::new();
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(raiz.to_path_buf(), 0)]);
    while let Some((dir, prof)) = cola.pop_front() {
        let nombre_dir = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        for (nombre, carpeta, marcador, _) in PLATAFORMAS {
            if nombre_dir == *carpeta
                && archivo_real(&dir.join(marcador))
                && !halladas
                    .iter()
                    .any(|h| h.nombre == *nombre && h.carpeta == dir)
            {
                halladas.push(Detectada {
                    nombre,
                    carpeta: dir.clone(),
                });
            }
        }
        if nombre_dir == ".config" {
            for (nombre, archivo) in ARCHIVOS_CONFIG {
                let ruta = dir.join(archivo);
                if archivo_real(&ruta) {
                    halladas.push(Detectada {
                        nombre,
                        carpeta: ruta,
                    });
                }
            }
        }
        if prof >= 5 {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut subs: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
                    && p.file_name().is_some_and(|n| n != ".git")
            })
            .collect();
        subs.sort();
        cola.extend(subs.into_iter().map(|s| (s, prof + 1)));
    }
    halladas
}

/// Reconoce el escritorio actual a partir de `XDG_CURRENT_DESKTOP` (incluye KDE Plasma).
pub fn detectar_por_xdg(xdg_current_desktop: &str) -> Option<&'static str> {
    for parte in xdg_current_desktop.split(':') {
        let t = parte.trim();
        if t.eq_ignore_ascii_case("KDE")
            || t.eq_ignore_ascii_case("plasma")
            || t.eq_ignore_ascii_case("kde-plasma")
            || t.eq_ignore_ascii_case("KDE Plasma")
        {
            return Some("KDE Plasma");
        }
        if let Some((nombre, _, _, _)) = PLATAFORMAS
            .iter()
            .find(|(n, _, _, _)| n.eq_ignore_ascii_case(t))
        {
            return Some(nombre);
        }
    }
    None
}

/// ¿Está instalada la sesión en este sistema? Mira los `.desktop` estándar de sesiones.
pub fn sesion_instalada(nombre: &str) -> bool {
    let escritorio = if nombre == "KDE Plasma" {
        "plasma"
    } else if let Some((_, _, _, e)) = PLATAFORMAS.iter().find(|p| p.0 == nombre) {
        e
    } else {
        return false;
    };
    ["/usr/share/wayland-sessions", "/usr/share/xsessions"]
        .iter()
        .any(|d| {
            Path::new(d).join(format!("{escritorio}.desktop")).is_file()
                || (nombre == "KDE Plasma" && Path::new(d).join("plasmax11.desktop").is_file())
                || (nombre == "Xfce" && Path::new(d).join("xfce4.desktop").is_file())
                || (nombre == "LXQt" && Path::new(d).join("lxqt-wayland.desktop").is_file())
        })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs;

    #[test]
    fn detecta_varias_plataformas_en_un_mismo_repositorio() {
        let base = std::env::temp_dir().join(format!("gea-plat-{}", std::process::id()));
        for (d, f) in [
            ("dot/.config/sway", "config"),
            ("dot/.config/niri", "config.kdl"),
            ("dot/.config/hypr", "hyprland.lua"),
            ("dot/.config/otra", "config"),
        ] {
            fs::create_dir_all(base.join(d)).unwrap();
            fs::write(base.join(d).join(f), "x").unwrap();
        }
        let r = detectar_plataformas(&base);
        let nombres: Vec<&str> = r.iter().map(|d| d.nombre).collect();
        assert!(
            nombres.contains(&"Sway") && nombres.contains(&"Niri") && nombres.contains(&"Hyprland")
        );
        assert_eq!(r.len(), 3); // «otra» no es una plataforma conocida
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn plataforma_desconocida_no_figura_como_instalada() {
        assert!(!sesion_instalada("NoExisteEsteEscritorio"));
    }
    #[test]
    fn reconoce_escritorios_y_archivos_sueltos() {
        let p = std::env::temp_dir().join(format!("gea-plataformas-extra-{}", std::process::id()));
        for (d, f) in [
            (".config/labwc", "rc.xml"),
            (".config/lxqt", "panel.conf"),
            (
                ".config/xfce4/xfconf/xfce-perchannel-xml",
                "xfce4-panel.xml",
            ),
            (".config", "wayfire.ini"),
            (".config", "kwinrc"),
        ] {
            std::fs::create_dir_all(p.join(d)).unwrap();
            std::fs::write(p.join(d).join(f), "fixture").unwrap();
        }
        let r = detectar_plataformas(&p);
        for n in ["labwc", "LXQt", "Xfce", "Wayfire", "KDE Plasma"] {
            assert!(r.iter().any(|d| d.nombre == n), "{n}");
        }
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn detecta_umbriel_por_config_toml() {
        let p = std::env::temp_dir().join(format!("gea-umbriel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join(".config/umbriel")).unwrap();
        // Sin config.toml no debe detectarse.
        assert!(detectar_plataformas(&p).is_empty());
        std::fs::write(p.join(".config/umbriel/config.toml"), "[general]\n").unwrap();
        let r = detectar_plataformas(&p);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].nombre, "Umbriel");
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn detecta_kde_plasma_por_xdg() {
        assert_eq!(detectar_por_xdg("KDE"), Some("KDE Plasma"));
        assert_eq!(detectar_por_xdg("plasma"), Some("KDE Plasma"));
        assert_eq!(detectar_por_xdg("foo:KDE"), Some("KDE Plasma"));
        assert_eq!(detectar_por_xdg("Hyprland"), Some("Hyprland"));
        assert_eq!(detectar_por_xdg("umbriel"), Some("Umbriel"));
        assert_eq!(detectar_por_xdg("Desconocido"), None);
    }
}
