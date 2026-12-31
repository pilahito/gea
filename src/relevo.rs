//! Relevo de shells en vivo: apaga las barras y paneles del escritorio anterior antes de arrancar
//! los del tema nuevo, y sabe volver a encenderlos al revertir.
//!
//! Solo se tocan procesos del usuario, de esta misma sesión, que sean un motor de shell conocido o
//! un script instalado en la carpeta de configuración de uno. Nunca sus hijos: podrían ser
//! aplicaciones abiertas desde el lanzador.

use crate::{motor, servicios};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const ARCHIVO: &str = "shell-previo.json";
/// Marca de entorno de lo que arranca el tema al aplicarse (ver `limpiar_del_tema`).
pub const MARCA: &str = "GEA_TEMA";
/// Margen, en segundos, para que el tema arranque todo lo suyo.
const VENTANA_ARRANQUE: u64 = 20;
const DOCK: &str = "nwg-dock-hyprland";
const INTERPRETES: &[&str] = &[
    "sh", "bash", "dash", "zsh", "fish", "python", "python3", "node", "gjs", "lua",
];
/// No dibujan el escritorio: son menús que se abren y se cierran.
const NO_SON_PANELES: &[&str] = &["Rofi"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proceso {
    #[serde(skip)]
    pid: u32,
    #[serde(skip)]
    padre: u32,
    args: Vec<String>,
    carpeta: PathBuf,
}

fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// Procesos del usuario en este mismo espacio de PID (una vista previa abierta queda fuera).
fn propios() -> Vec<Proceso> {
    let espacio = fs::read_link("/proc/self/ns/pid").ok();
    let Ok(uid) = fs::metadata("/proc/self").map(|m| m.uid()) else {
        return Vec::new();
    };
    let Ok(rd) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    rd.filter_map(Result::ok)
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let d = e.path();
            if e.metadata().ok()?.uid() != uid || fs::read_link(d.join("ns/pid")).ok() != espacio {
                return None;
            }
            let args: Vec<String> = fs::read(d.join("cmdline"))
                .ok()?
                .split(|c| *c == 0)
                .filter(|a| !a.is_empty())
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let estado = fs::read_to_string(d.join("stat")).ok()?;
            let padre = estado
                .rsplit_once(')')?
                .1
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()?;
            (!args.is_empty()).then(|| Proceso {
                pid,
                padre,
                args,
                carpeta: fs::read_link(d.join("cwd")).unwrap_or_else(|_| "/".into()),
            })
        })
        .collect()
}

/// Archivo que ejecuta un intérprete: el primer argumento que no sea una opción. Con `-c` es
/// código suelto, no un archivo.
fn guion(args: &[String]) -> Option<&str> {
    let programa = base(args.first()?);
    if !INTERPRETES.contains(&programa) || args.iter().any(|a| a == "-c") {
        return None;
    }
    args[1..]
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(String::as_str)
}

fn es_panel(args: &[String], config: &Path) -> bool {
    let Some(programa) = args.first().map(|a| base(a)) else {
        return false;
    };
    if crate::escritorio::es_propia(args) {
        return false;
    }
    let motores = || {
        motor::MOTORES
            .iter()
            .filter(|m| !NO_SON_PANELES.contains(&m.nombre))
    };
    if programa == DOCK
        || servicios::BARRAS_SHELL.contains(&programa)
        || servicios::NOTIFICACIONES.contains(&programa)
        || motores().any(|m| m.programas.contains(&programa))
    {
        return true;
    }
    let Some(guion) = guion(args) else {
        return false;
    };
    let real = fs::canonicalize(guion).unwrap_or_else(|_| PathBuf::from(guion));
    motores().any(|m| real.starts_with(config.join(m.carpeta)))
}

fn paneles(config: &Path) -> Vec<Proceso> {
    let casa = config.parent().unwrap_or(config);
    con_lanzadores(propios(), config, casa)
}

/// Los paneles y, subiendo por sus padres, los guiones personales que los lanzaron: algunos
/// shells solo arrancan bien desde el suyo, que les prepara el entorno.
fn con_lanzadores(todos: Vec<Proceso>, config: &Path, casa: &Path) -> Vec<Proceso> {
    let mut elegidos: HashSet<u32> = todos
        .iter()
        .filter(|p| es_panel(&p.args, config))
        .map(|p| p.pid)
        .collect();
    loop {
        let nuevos: Vec<u32> = todos
            .iter()
            .filter(|p| !elegidos.contains(&p.pid))
            // Solo guiones del usuario: nunca el gestor de sesión ni nada del sistema.
            .filter(|p| guion(&p.args).is_some_and(|g| Path::new(g).starts_with(casa)))
            .filter(|p| {
                todos
                    .iter()
                    .any(|h| h.padre == p.pid && elegidos.contains(&h.pid))
            })
            .map(|p| p.pid)
            .collect();
        if nuevos.is_empty() {
            break;
        }
        elegidos.extend(nuevos);
    }
    todos
        .into_iter()
        .filter(|p| elegidos.contains(&p.pid))
        .collect()
}

fn senal(s: &str, pids: impl Iterator<Item = u32>) {
    let lista: Vec<String> = pids.map(|p| p.to_string()).collect();
    if !lista.is_empty() {
        let _ = Command::new("kill")
            .arg(s)
            .args(lista)
            .stderr(Stdio::null())
            .status();
    }
}

fn apagar(config: &Path) -> Vec<Proceso> {
    let vistos = paneles(config);
    // Primero los guiones vigilantes: si no, volverían a levantar lo que se apaga.
    let vigilante = |p: &&Proceso| INTERPRETES.contains(&base(&p.args[0]));
    senal("-TERM", vistos.iter().filter(vigilante).map(|p| p.pid));
    senal(
        "-TERM",
        vistos.iter().filter(|p| !vigilante(p)).map(|p| p.pid),
    );
    for _ in 0..15 {
        std::thread::sleep(Duration::from_millis(100));
        if paneles(config).is_empty() {
            return vistos;
        }
    }
    senal("-KILL", paneles(config).iter().map(|p| p.pid));
    vistos
}

/// Los que arrancaron a los demás: relanzarlos basta para recuperar el conjunto.
fn raices(todos: &[Proceso]) -> Vec<Proceso> {
    let pids: HashSet<u32> = todos.iter().map(|p| p.pid).collect();
    todos
        .iter()
        .filter(|p| !pids.contains(&p.padre))
        .cloned()
        .collect()
}

/// Apaga el shell en marcha y apunta en la copia cómo volver a encenderlo.
pub fn apagar_y_anotar(config: &Path, copia: &Path) -> Result<(), String> {
    let previos = raices(&paneles(config));
    crate::biblioteca::guardar_json(&copia.join(ARCHIVO), &previos)?;
    apagar(config);
    Ok(())
}

/// Momento de arranque de un proceso, en segundos desde 1970.
fn nacido(pid: u32) -> Option<u64> {
    let estado = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks: u64 = estado
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    let inicio: u64 = fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    Some(inicio + ticks / 100)
}

/// Cierra lo que el tema dejó en segundo plano al aplicarse (portapapeles, applets…): lleva la
/// marca y nació justo entonces. Una app abierta después desde sus paneles hereda la marca, pero
/// no la hora, así que no se toca. El fondo de pantalla tampoco.
fn limpiar_del_tema(copia: &Path) {
    let Some(aplicado) = fs::metadata(copia.join(ARCHIVO))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
    else {
        return;
    };
    let marca = format!("{MARCA}=1");
    let del_tema = propios().into_iter().filter(|p| {
        !servicios::FONDOS.contains(&base(&p.args[0]))
            && nacido(p.pid).is_some_and(|n| n + 1 >= aplicado && n <= aplicado + VENTANA_ARRANQUE)
            && fs::read(format!("/proc/{}/environ", p.pid))
                .is_ok_and(|e| e.split(|c| *c == 0).any(|v| v == marca.as_bytes()))
    });
    senal("-TERM", del_tema.map(|p| p.pid));
}

/// Al revertir: apaga el shell del tema y enciende el que había.
pub fn restaurar(config: &Path, copia: &Path) {
    let Some(previos) = fs::read(copia.join(ARCHIVO))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Proceso>>(&b).ok())
    else {
        return;
    };
    apagar(config);
    limpiar_del_tema(copia);
    for p in previos {
        let Some((programa, args)) = p.args.split_first() else {
            continue;
        };
        let carpeta = if p.carpeta.is_dir() {
            p.carpeta.as_path()
        } else {
            Path::new("/")
        };
        let _ = Command::new("setsid")
            .arg("-f")
            .arg(programa)
            .args(args)
            .current_dir(carpeta)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reconoce_paneles_y_deja_en_paz_lo_demas() {
        let c = Path::new("/home/x/.config");
        for si in [
            v(&["waybar"]),
            v(&["/usr/bin/quickshell", "-p", "/a"]),
            v(&["pleamar", "--scene", "/home/x/.config/pleamar/a.plm"]),
            v(&["/bin/sh", "/home/x/.config/pleamar/bin/vigila", "a"]),
        ] {
            assert!(es_panel(&si, c), "{si:?}");
        }
        for no in [
            v(&["brave", "/home/x/.config/pleamar/a.html"]),
            v(&["nvim", "/home/x/.config/waybar/config"]),
            v(&["/bin/bash", "-l", "-c", "/home/x/.config/pleamar/bin/a"]),
            v(&["/bin/sh", "/home/x/trabajo.sh", "/home/x/.config/waybar/a"]),
            v(&["rofi", "-show", "drun"]),
            v(&["awww-daemon"]),
        ] {
            assert!(!es_panel(&no, c), "{no:?}");
        }
    }

    #[test]
    fn sube_hasta_el_guion_del_usuario_pero_no_al_sistema() {
        let p = |pid, padre, a: &[&str]| Proceso {
            pid,
            padre,
            args: v(a),
            carpeta: "/".into(),
        };
        let todos = vec![
            p(1, 0, &["systemd"]),
            p(2, 1, &["python3", "/usr/bin/uwsm", "start"]),
            p(3, 2, &["sh", "/home/x/.config/hypr/gea-paneles.sh"]),
            p(4, 3, &["python3", "/home/x/shell/bin/mio", "run"]),
            p(5, 4, &["quickshell", "--path", "/home/x/shell"]),
            p(6, 5, &["brave"]),
        ];
        let r = con_lanzadores(todos, Path::new("/home/x/.config"), Path::new("/home/x"));
        assert_eq!(r.iter().map(|p| p.pid).collect::<Vec<_>>(), [3, 4, 5]);
        assert_eq!(raices(&r).len(), 1);
    }

    #[test]
    fn solo_se_relanzan_las_raices() {
        let p = |pid, padre| Proceso {
            pid,
            padre,
            args: v(&["waybar"]),
            carpeta: "/".into(),
        };
        let r = raices(&[p(10, 1), p(11, 10), p(12, 11), p(20, 1)]);
        assert_eq!(r.iter().map(|p| p.pid).collect::<Vec<_>>(), [10, 20]);
    }
}
