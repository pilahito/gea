//! Detector de servicios de interfaz solapados por categoría y detención/relanzado seguro.
//!
//! Solo actúa sobre procesos pertenecientes al usuario actual (comparando `Uid:` en
//! `/proc/<pid>/status` con `/proc/self/status`), sin `sudo` ni `unsafe`.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CategoriaServicio {
    BarraShell,
    Dock,
    Notificaciones,
    Fondos,
}

impl CategoriaServicio {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::BarraShell => "Barra / shell",
            Self::Dock => "Dock",
            Self::Notificaciones => "Notificaciones",
            Self::Fondos => "Fondos",
        }
    }
}

pub const BARRAS_SHELL: &[&str] = &[
    "waybar",
    "quickshell",
    "ags",
    "eww",
    "ignis",
    "polybar",
    "plasmashell",
    "mandara",
];
pub const DOCKS: &[&str] = &["nwg-dock-hyprland", "gea-dock", "cairo-dock", "plank"];
pub const NOTIFICACIONES: &[&str] = &["dunst", "mako", "swaync"];
pub const FONDOS: &[&str] = &[
    "swww-daemon",
    "awww-daemon",
    "hyprpaper",
    "swaybg",
    "mpvpaper",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcesoUsuario {
    pub pid: u32,
    pub nombre: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictoServicio {
    pub categoria: CategoriaServicio,
    pub nombre: String,
    pub pids: Vec<u32>,
    pub sustituto: String,
}

/// Clasifica un nombre de proceso en una categoría de interfaz conocida.
pub fn categoria_de(nombre: &str) -> Option<CategoriaServicio> {
    let n = nombre.trim().to_ascii_lowercase();
    if BARRAS_SHELL.contains(&n.as_str()) {
        Some(CategoriaServicio::BarraShell)
    } else if DOCKS.contains(&n.as_str()) {
        Some(CategoriaServicio::Dock)
    } else if NOTIFICACIONES.contains(&n.as_str()) {
        Some(CategoriaServicio::Notificaciones)
    } else if FONDOS.contains(&n.as_str()) {
        Some(CategoriaServicio::Fondos)
    } else {
        None
    }
}

/// Determina qué servicio conocido podría estar sustituyendo una carpeta o motor de perfil.
pub fn normalizar_sustituto(nombre: &str) -> Option<(CategoriaServicio, &'static str)> {
    let l = nombre.trim().to_ascii_lowercase();
    if let Some(s) = ["swww", "swww-daemon"].into_iter().find(|x| l == *x) {
        let _ = s;
        return Some((CategoriaServicio::Fondos, "swww-daemon"));
    }
    if l == "nwg-dock-hyprland" || l == "nwg-dock" {
        return Some((CategoriaServicio::Dock, "nwg-dock-hyprland"));
    }
    if l == "qs" || l == "quickshell" {
        return Some((CategoriaServicio::BarraShell, "quickshell"));
    }
    let cat = categoria_de(&l)?;
    let canon = BARRAS_SHELL
        .iter()
        .chain(DOCKS)
        .chain(NOTIFICACIONES)
        .chain(FONDOS)
        .find(|x| **x == l)?;
    Some((cat, canon))
}

/// Detecta conflictos entre una lista de procesos activos y los sustitutos declarados por el perfil.
/// Solo reporta procesos cuya categoría coincide con alguno de los sustitutos y con nombre distinto.
pub fn detectar_conflictos(
    activos: &[ProcesoUsuario],
    sustitutos: &[String],
) -> Vec<ConflictoServicio> {
    let mut por_categoria: Vec<(CategoriaServicio, String)> = Vec::new();
    for s in sustitutos {
        if let Some((cat, canon)) = normalizar_sustituto(s) {
            if !por_categoria.iter().any(|(c, n)| *c == cat && n == canon) {
                por_categoria.push((cat, canon.to_string()));
            }
        }
    }
    let mut conflictos: Vec<ConflictoServicio> = Vec::new();
    for (cat, sustituto) in por_categoria {
        for p in activos {
            let p_low = p.nombre.trim().to_ascii_lowercase();
            if categoria_de(&p_low) != Some(cat) || p_low == sustituto {
                continue;
            }
            if let Some(ex) = conflictos
                .iter_mut()
                .find(|c| c.categoria == cat && c.nombre == p_low)
            {
                if !ex.pids.contains(&p.pid) {
                    ex.pids.push(p.pid);
                }
            } else {
                conflictos.push(ConflictoServicio {
                    categoria: cat,
                    nombre: p_low,
                    pids: vec![p.pid],
                    sustituto: sustituto.clone(),
                });
            }
        }
    }
    conflictos.sort_by(|a, b| a.categoria.cmp(&b.categoria).then(a.nombre.cmp(&b.nombre)));
    conflictos
}

fn leer_uid_status(ruta_status: &Path) -> Option<u32> {
    let txt = fs::read_to_string(ruta_status).ok()?;
    txt.lines().find_map(|l| {
        let rest = l.strip_prefix("Uid:")?;
        rest.split_whitespace().next()?.parse::<u32>().ok()
    })
}

fn nombre_desde_proc(proc_dir: &Path) -> Option<String> {
    if let Ok(comm) = fs::read_to_string(proc_dir.join("comm")) {
        let c = comm.trim();
        if !c.is_empty() {
            return Some(c.to_string());
        }
    }
    let exe = fs::read_link(proc_dir.join("exe")).ok()?;
    exe.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Lista únicamente los procesos de interfaz conocidos pertenecientes al usuario actual.
pub fn listar_procesos_usuario() -> Vec<ProcesoUsuario> {
    let Some(mi_uid) = leer_uid_status(Path::new("/proc/self/status")) else {
        return Vec::new();
    };
    let Ok(rd) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut salida = Vec::new();
    for entry in rd.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let p = entry.path();
        if leer_uid_status(&p.join("status")) != Some(mi_uid) {
            continue;
        }
        if let Some(nombre) = nombre_desde_proc(&p) {
            if categoria_de(&nombre).is_some() {
                salida.push(ProcesoUsuario { pid, nombre });
            }
        }
    }
    salida
}

/// Detecta conflictos activos del usuario frente a una lista de componentes/sustitutos del perfil.
pub fn detectar_conflictos_actuales(sustitutos: &[String]) -> Vec<ConflictoServicio> {
    detectar_conflictos(&listar_procesos_usuario(), sustitutos)
}

/// Valida que un nombre de servicio pertenezca estrictamente a la lista blanca conocida.
pub fn es_servicio_conocido(nombre: &str) -> bool {
    categoria_de(nombre).is_some()
}

/// Detiene limpiamente con `SIGTERM` los servicios seleccionados pertenecientes al usuario actual.
/// Devuelve la lista deduplicada de nombres efectivamente señalizados (para poder relanzarlos en rollback).
pub fn detener_servicios(nombres: &[String]) -> Vec<String> {
    let permitidos: BTreeSet<String> = nombres
        .iter()
        .map(|n| n.trim().to_ascii_lowercase())
        .filter(|n| es_servicio_conocido(n))
        .collect();
    if permitidos.is_empty() {
        return Vec::new();
    }
    let activos = listar_procesos_usuario();
    let mut detenidos = BTreeSet::new();
    for proc_u in activos {
        let low = proc_u.nombre.to_ascii_lowercase();
        if !permitidos.contains(&low) {
            continue;
        }
        // Envía SIGTERM mediante `kill` solo a PIDs ya filtrados por el UID actual.
        let ok = Command::new("kill")
            .args(["-TERM", &proc_u.pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            detenidos.insert(low);
        }
    }
    detenidos.into_iter().collect()
}

/// Relanza de forma desacoplada los servicios conocidos que habían sido detenidos antes del cambio.
pub fn relanzar_servicios(nombres: &[String]) -> Vec<String> {
    let mut avisos = Vec::new();
    for n in nombres {
        let limpio = n.trim().to_ascii_lowercase();
        if !es_servicio_conocido(&limpio) {
            continue;
        }
        let res = Command::new(&limpio)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
        if let Err(e) = res {
            avisos.push(format!("no se pudo relanzar {limpio}: {e}"));
        }
    }
    avisos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn detecta_conflictos_por_categoria_y_no_mezcla_otras() {
        let activos = vec![
            ProcesoUsuario {
                pid: 100,
                nombre: "waybar".into(),
            },
            ProcesoUsuario {
                pid: 101,
                nombre: "dunst".into(),
            },
            ProcesoUsuario {
                pid: 102,
                nombre: "hyprpaper".into(),
            },
            ProcesoUsuario {
                pid: 103,
                nombre: "nwg-dock-hyprland".into(),
            },
            ProcesoUsuario {
                pid: 104,
                nombre: "firefox".into(),
            },
        ];

        // Un perfil con quickshell solo solapa con barra/shell (waybar), no con dunst/hyprpaper/dock.
        let c = detectar_conflictos(&activos, &["Quickshell".into()]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].categoria, CategoriaServicio::BarraShell);
        assert_eq!(c[0].nombre, "waybar");
        assert_eq!(c[0].sustituto, "quickshell");
        assert_eq!(c[0].pids, vec![100]);

        // Un perfil con swaync y swww solo solapa con dunst e hyprpaper.
        let c2 = detectar_conflictos(&activos, &["swaync".into(), "swww".into()]);
        assert_eq!(c2.len(), 2);
        assert!(c2
            .iter()
            .any(|x| x.nombre == "dunst" && x.sustituto == "swaync"));
        assert!(c2
            .iter()
            .any(|x| x.nombre == "hyprpaper" && x.sustituto == "swww-daemon"));

        // Mismo servicio activo no es conflicto consigo mismo.
        let c3 = detectar_conflictos(&activos, &["waybar".into()]);
        assert!(c3.is_empty());
    }

    #[test]
    fn valida_lista_blanca_de_servicios() {
        assert!(es_servicio_conocido("waybar"));
        assert!(es_servicio_conocido("gea-dock"));
        assert!(!es_servicio_conocido("bash"));
        assert!(!es_servicio_conocido("rm"));
        assert!(!es_servicio_conocido("../waybar"));
    }
}
