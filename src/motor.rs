//! Motores de shell que Gea reconoce: el programa que dibuja la barra, los paneles y los widgets
//! (Quickshell, pleamar, EWW, AGS, Ignis, Waybar). Son distintos del compositor (Hyprland, Sway…):
//! un mismo motor funciona en varios compositores, y un shell como Vitreus o caelestia es una
//! configuración hecha para un motor.
//!
//! Como en `plataforma`, Gea no traduce nada: detecta qué motor usa el repositorio (por el nombre
//! de su carpeta de configuración y un archivo marcador) y comprueba si el programa está instalado.
//! Instalar el motor queda para el usuario, con su gestor de paquetes y su contraseña.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Cómo se reconoce un archivo marcador: nombre exacto o extensión.
#[derive(Debug, Clone, Copy)]
pub enum Marcador {
    Nombre(&'static str),
    Extension(&'static str),
}

pub struct Motor {
    pub nombre: &'static str,
    /// Carpeta de configuración, la que va en `~/.config/<carpeta>`.
    pub carpeta: &'static str,
    pub marcadores: &'static [Marcador],
    /// Programas que indican que el motor está instalado (basta con uno).
    pub programas: &'static [&'static str],
}

use Marcador::{Extension as Ext, Nombre as Nom};

pub const MOTORES: &[Motor] = &[
    Motor {
        nombre: "Noctalia",
        carpeta: "noctalia",
        marcadores: &[
            Nom("settings.toml"),
            Nom("settings.json"),
            Nom("dock.toml"),
            Nom("dock.toml.tmpl"),
        ],
        programas: &["noctalia"],
    },
    Motor {
        nombre: "Quickshell",
        carpeta: "quickshell",
        marcadores: &[Nom("shell.qml"), Ext("qml")],
        programas: &["quickshell", "qs"],
    },
    Motor {
        nombre: "pleamar",
        carpeta: "pleamar",
        marcadores: &[Ext("plm")],
        programas: &["pleamar"],
    },
    Motor {
        nombre: "EWW",
        carpeta: "eww",
        marcadores: &[Nom("eww.yuck"), Ext("yuck")],
        programas: &["eww"],
    },
    Motor {
        nombre: "AGS",
        carpeta: "ags",
        marcadores: &[Ext("ts"), Ext("tsx"), Ext("js")],
        programas: &["ags"],
    },
    Motor {
        nombre: "Ignis",
        carpeta: "ignis",
        marcadores: &[Nom("config.py")],
        programas: &["ignis"],
    },
    Motor {
        nombre: "Waybar",
        carpeta: "waybar",
        marcadores: &[Nom("config"), Nom("config.jsonc"), Nom("style.css")],
        programas: &["waybar"],
    },
    Motor {
        nombre: "Polybar",
        carpeta: "polybar",
        marcadores: &[Nom("config.ini")],
        programas: &["polybar"],
    },
    Motor {
        nombre: "Rofi",
        carpeta: "rofi",
        marcadores: &[Nom("config.rasi")],
        programas: &["rofi"],
    },
    Motor {
        nombre: "Mandara",
        carpeta: "mandara",
        marcadores: &[Nom("config.toml"), Nom("settings.json"), Nom("theme.toml")],
        programas: &["mandara"],
    },
    Motor {
        nombre: "Mako",
        carpeta: "mako",
        marcadores: &[Nom("config")],
        programas: &["mako"],
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detectado {
    pub nombre: &'static str,
    pub carpeta: PathBuf,
}

/// ¿Hay dentro de `dir` (hasta 3 niveles) algún archivo que cumpla un marcador?
fn tiene_marcador(dir: &Path, marcadores: &[Marcador]) -> bool {
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(dir.to_path_buf(), 0)]);
    while let Some((d, prof)) = cola.pop_front() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) {
                let nombre = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
                let cumple = marcadores.iter().any(|m| match m {
                    Marcador::Nombre(n) => nombre == *n,
                    Marcador::Extension(x) => ext == *x,
                });
                if cumple {
                    return true;
                }
            } else if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir())
                && prof < 3
                && p.file_name().is_some_and(|n| n != ".git")
            {
                cola.push_back((p, prof + 1));
            }
        }
    }
    false
}

/// Busca carpetas de motores conocidos en el repositorio (máx. 5 niveles, sin entrar en `.git`).
pub fn detectar_motores(raiz: &Path) -> Vec<Detectado> {
    let mut halladas = Vec::new();
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(raiz.to_path_buf(), 0)]);
    while let Some((dir, prof)) = cola.pop_front() {
        let nombre_dir = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if let Some(m) = MOTORES.iter().find(|m| m.carpeta == nombre_dir) {
            if tiene_marcador(&dir, m.marcadores) {
                halladas.push(Detectado {
                    nombre: m.nombre,
                    carpeta: dir.clone(),
                });
                continue; // no se busca otro motor dentro del mismo
            }
        }
        // Repos Quickshell que guardan su punto de entrada en `shell/shell.qml` (ej. alpora).
        if nombre_dir == "shell"
            && std::fs::symlink_metadata(dir.join("shell.qml")).is_ok_and(|m| m.is_file())
        {
            halladas.push(Detectado {
                nombre: "Quickshell",
                carpeta: dir.clone(),
            });
            continue;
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

/// ¿Está el programa en algún directorio del PATH?
fn en_path(programa: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(programa).is_file()))
        .unwrap_or(false)
}

/// ¿Está instalado el motor? Busca sus programas en el PATH.
pub fn motor_instalado(nombre: &str) -> bool {
    MOTORES
        .iter()
        .find(|m| m.nombre == nombre)
        .is_some_and(|m| m.programas.iter().any(|p| en_path(p)))
}

/// Motores que este sistema tiene instalados, para que Gea ofrezca primero lo que ya funciona.
pub fn motores_instalados() -> Vec<&'static str> {
    MOTORES
        .iter()
        .filter(|m| m.programas.iter().any(|p| en_path(p)))
        .map(|m| m.nombre)
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-motor-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn detecta_cada_motor_por_carpeta_y_marcador() {
        let base = tmp("todos");
        for (d, f) in [
            (".config/quickshell/mio", "shell.qml"),
            (".config/pleamar/shells/vitreus", "vitreus.plm"),
            (".config/eww", "eww.yuck"),
            (".config/ags", "app.ts"),
            (".config/ignis", "config.py"),
            (".config/waybar", "config.jsonc"),
        ] {
            fs::create_dir_all(base.join(d)).unwrap();
            fs::write(base.join(d).join(f), "x").unwrap();
        }
        let mut nombres: Vec<&str> = detectar_motores(&base).iter().map(|d| d.nombre).collect();
        nombres.sort();
        assert_eq!(
            nombres,
            vec!["AGS", "EWW", "Ignis", "Quickshell", "Waybar", "pleamar"]
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn carpeta_con_nombre_de_motor_sin_marcador_no_cuenta() {
        let base = tmp("vacia");
        fs::create_dir_all(base.join(".config/quickshell")).unwrap();
        fs::write(base.join(".config/quickshell/LEEME.md"), "x").unwrap();
        assert!(detectar_motores(&base).is_empty());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn motor_desconocido_no_figura_como_instalado() {
        assert!(!motor_instalado("NoExisteEsteMotor"));
    }

    #[test]
    fn detecta_quickshell_en_carpeta_shell_como_alpora() {
        let base = tmp("alpora-shell");
        fs::create_dir_all(base.join("shell")).unwrap();
        fs::write(base.join("shell/shell.qml"), "import Quickshell\n").unwrap();
        let det = detectar_motores(&base);
        assert_eq!(det.len(), 1);
        assert_eq!(det[0].nombre, "Quickshell");
        assert_eq!(det[0].carpeta, base.join("shell"));
        fs::remove_dir_all(base).unwrap();
    }
}
