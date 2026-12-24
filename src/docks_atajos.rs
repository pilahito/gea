//! Preajustes de Docks/Barras (`docks.json`) y perfiles de Atajos de teclado (`atajos.json`)
//! sincronizables con Hyprland (`.conf` / `.lua`), con bloques delimitados idempotentes.

use crate::{biblioteca, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MARCA_ATAJOS_INICIO_CONF: &str = "# >>> GEA ATAJOS START";
pub const MARCA_ATAJOS_FIN_CONF: &str = "# <<< GEA ATAJOS END";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetDock {
    MacosFlotante,
    DockLateral,
    BarraMinimalista,
    IslasFlotantes,
}

impl PresetDock {
    pub fn todos() -> &'static [Self] {
        &[
            Self::MacosFlotante,
            Self::DockLateral,
            Self::BarraMinimalista,
            Self::IslasFlotantes,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::MacosFlotante => "macos_flotante",
            Self::DockLateral => "dock_lateral",
            Self::BarraMinimalista => "barra_minimalista",
            Self::IslasFlotantes => "islas_flotantes",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::MacosFlotante => "Dock flotante estilo macOS",
            Self::DockLateral => "Dock lateral",
            Self::BarraMinimalista => "Barra minimalista",
            Self::IslasFlotantes => "Islas flotantes",
        }
    }

    pub fn descripcion(self) -> &'static str {
        match self {
            Self::MacosFlotante => "Dock inferior centrado, esquinas redondeadas, iconos grandes y ocultación automática opcional.",
            Self::DockLateral => "Dock vertical compacto pegado al borde izquierdo o derecho para aprovechar toda la altura.",
            Self::BarraMinimalista => "Barra superior fina y limpia con reloj, espacios de trabajo e indicadores esenciales.",
            Self::IslasFlotantes => "Cápsulas/islas independientes flotantes en lugar de una barra continua de borde a borde.",
        }
    }

    /// Comandos opcionales de Hyprland IPC para vista previa instantánea del estilo.
    pub fn comandos_preview_hyprland(self) -> &'static [&'static str] {
        match self {
            Self::MacosFlotante => &[
                "keyword general:gaps_out 14",
                "keyword decoration:rounding 14",
            ],
            Self::DockLateral => &[
                "keyword general:gaps_out 10",
                "keyword decoration:rounding 8",
            ],
            Self::BarraMinimalista => &[
                "keyword general:gaps_out 6",
                "keyword decoration:rounding 4",
            ],
            Self::IslasFlotantes => &[
                "keyword general:gaps_out 16",
                "keyword decoration:rounding 16",
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDock {
    pub preset: PresetDock,
    pub posicion: String,
    pub tamano_iconos: u16,
    pub auto_ocultar: bool,
}

impl Default for ConfigDock {
    fn default() -> Self {
        Self {
            preset: PresetDock::MacosFlotante,
            posicion: "bottom".into(),
            tamano_iconos: 44,
            auto_ocultar: false,
        }
    }
}

pub fn ruta_docks() -> PathBuf {
    rutas::dir_config().join("docks.json")
}

pub fn cargar_dock_en(ruta: &Path) -> ConfigDock {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return ConfigDock::default();
    }
    fs::read(ruta)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_dock_en(ruta: &Path, cfg: &ConfigDock) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("docks.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(ruta, cfg)
}

/// Combinación de teclado gestionada por Gea dentro de un perfil/capa de atajos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Atajo {
    pub modificadores: String,
    pub tecla: String,
    pub accion: String,
    pub descripcion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerfilAtajos {
    pub id: String,
    pub nombre: String,
    pub atajos: Vec<Atajo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroAtajos {
    pub perfil_activo: String,
    pub perfiles: Vec<PerfilAtajos>,
}

impl Default for RegistroAtajos {
    fn default() -> Self {
        Self {
            perfil_activo: "estandar".into(),
            perfiles: vec![
                PerfilAtajos {
                    id: "estandar".into(),
                    nombre: "Estándar (Hyprland/Wayland)".into(),
                    atajos: vec![
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "Q".into(),
                            accion: "exec kitty".into(),
                            descripcion: "Abrir terminal".into(),
                        },
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "C".into(),
                            accion: "killactive".into(),
                            descripcion: "Cerrar ventana activa".into(),
                        },
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "E".into(),
                            accion: "exec dolphin".into(),
                            descripcion: "Abrir gestor de archivos".into(),
                        },
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "Space".into(),
                            accion: "exec rofi -show drun".into(),
                            descripcion: "Lanzador de aplicaciones".into(),
                        },
                    ],
                },
                PerfilAtajos {
                    id: "productivo".into(),
                    nombre: "Flujo rápido (vim/tiling)".into(),
                    atajos: vec![
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "Return".into(),
                            accion: "exec kitty".into(),
                            descripcion: "Abrir terminal".into(),
                        },
                        Atajo {
                            modificadores: "SUPER SHIFT".into(),
                            tecla: "Q".into(),
                            accion: "killactive".into(),
                            descripcion: "Cerrar ventana activa".into(),
                        },
                        Atajo {
                            modificadores: "SUPER".into(),
                            tecla: "D".into(),
                            accion: "exec rofi -show drun".into(),
                            descripcion: "Lanzador de aplicaciones".into(),
                        },
                    ],
                },
            ],
        }
    }
}

pub fn ruta_atajos() -> PathBuf {
    rutas::dir_config().join("atajos.json")
}

pub fn cargar_atajos_en(ruta: &Path) -> RegistroAtajos {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return RegistroAtajos::default();
    }
    fs::read(ruta)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_atajos_en(ruta: &Path, reg: &RegistroAtajos) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("atajos.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(ruta, reg)
}

fn campo_seguro(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains(['\n', '\r', '\0'])
}

/// Genera un bloque delimitado idempotente para `hyprland.conf`.
pub fn renderizar_bloque_hyprland_conf(perfil: &PerfilAtajos) -> Result<String, String> {
    let mut lineas = vec![
        MARCA_ATAJOS_INICIO_CONF.to_string(),
        format!("# Perfil activo: {}", perfil.nombre.replace('\n', " ")),
    ];
    for a in &perfil.atajos {
        if !campo_seguro(&a.modificadores) || !campo_seguro(&a.tecla) || !campo_seguro(&a.accion) {
            return Err(format!("atajo con caracteres inválidos: {}", a.descripcion));
        }
        lineas.push(format!(
            "bind = {}, {}, {}",
            a.modificadores.trim(),
            a.tecla.trim(),
            a.accion.trim()
        ));
    }
    lineas.push(MARCA_ATAJOS_FIN_CONF.to_string());
    Ok(lineas.join("\n"))
}

/// Inserta o actualiza de forma idempotente el bloque de atajos en `contenido`.
pub fn inyectar_bloque_conf(contenido: &str, bloque: &str) -> String {
    if let (Some(ini), Some(fin)) = (
        contenido.find(MARCA_ATAJOS_INICIO_CONF),
        contenido.find(MARCA_ATAJOS_FIN_CONF),
    ) {
        if fin >= ini {
            let fin_total = fin + MARCA_ATAJOS_FIN_CONF.len();
            let antes = contenido[..ini].trim_end_matches('\n');
            let despues = contenido[fin_total..].trim_start_matches('\n');
            return if despues.is_empty() {
                format!("{antes}\n\n{bloque}\n")
            } else {
                format!("{antes}\n\n{bloque}\n\n{despues}")
            };
        }
    }
    let base = contenido.trim_end();
    if base.is_empty() {
        format!("{bloque}\n")
    } else {
        format!("{base}\n\n{bloque}\n")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir_tmp(n: &str) -> PathBuf {
        let s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("gea-docks-atajos-{n}-{s}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn guarda_y_carga_dock_y_atajos() {
        let d = dir_tmp("cfg");
        let rd = d.join("docks.json");
        let ra = d.join("atajos.json");
        let dock = ConfigDock {
            preset: PresetDock::IslasFlotantes,
            posicion: "top".into(),
            tamano_iconos: 38,
            auto_ocultar: true,
        };
        guardar_dock_en(&rd, &dock).unwrap();
        assert_eq!(cargar_dock_en(&rd), dock);

        let reg = RegistroAtajos::default();
        guardar_atajos_en(&ra, &reg).unwrap();
        assert_eq!(cargar_atajos_en(&ra).perfil_activo, "estandar");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn bloque_atajos_es_idempotente_y_rechaza_saltos_de_linea() {
        let reg = RegistroAtajos::default();
        let b1 = renderizar_bloque_hyprland_conf(&reg.perfiles[0]).unwrap();
        let base = "general { gaps_in = 5 }\n";
        let once = inyectar_bloque_conf(base, &b1);
        let twice = inyectar_bloque_conf(&once, &b1);
        assert_eq!(once, twice);
        assert!(once.contains("bind = SUPER, Q, exec kitty"));

        let malo = PerfilAtajos {
            id: "x".into(),
            nombre: "x".into(),
            atajos: vec![Atajo {
                modificadores: "SUPER".into(),
                tecla: "Q\nexec rm".into(),
                accion: "exec kitty".into(),
                descripcion: "malo".into(),
            }],
        };
        assert!(renderizar_bloque_hyprland_conf(&malo).is_err());
    }
}
