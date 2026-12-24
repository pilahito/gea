//! Módulo `Diversión` (`Divertidos`): sistema de ganchos (hooks) completamente desacoplado
//! del núcleo de Gea para bienvenidas/arranques aleatorios, `fastfetch` temático, imagen/foto
//! aleatoria al abrir terminal o iniciar sesión y widgets/textos/iconos anime opcionales.

use crate::{biblioteca, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDiversion {
    pub habilitado: bool,
    pub bienvenida_aleatoria: bool,
    pub fastfetch_tematico: bool,
    pub imagen_aleatoria_terminal: bool,
    pub carpeta_imagenes: Option<String>,
    pub estilo_fastfetch: String,
    pub widgets_anime: bool,
    pub textos_e_iconos_divertidos: bool,
}

impl Default for ConfigDiversion {
    fn default() -> Self {
        Self {
            habilitado: false,
            bienvenida_aleatoria: false,
            fastfetch_tematico: false,
            imagen_aleatoria_terminal: false,
            carpeta_imagenes: None,
            estilo_fastfetch: "clasico".into(),
            widgets_anime: false,
            textos_e_iconos_divertidos: false,
        }
    }
}

pub fn ruta_diversion() -> PathBuf {
    rutas::dir_config().join("diversion.json")
}

pub fn cargar_en(ruta: &Path) -> ConfigDiversion {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return ConfigDiversion::default();
    }
    fs::read(ruta)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_en(ruta: &Path, cfg: &ConfigDiversion) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("diversion.json no puede ser un enlace simbólico".into());
    }
    if let Some(carpeta) = cfg.carpeta_imagenes.as_deref() {
        let p = Path::new(carpeta);
        if !carpeta.trim().is_empty()
            && (!p.is_absolute()
                || fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
        {
            return Err(
                "la carpeta de imágenes debe ser absoluta y no ser un enlace simbólico".into(),
            );
        }
    }
    biblioteca::guardar_json(ruta, cfg)
}

/// Extensiones admitidas para selección de imagen aleatoria en ganchos de terminal/bienvenida.
fn es_imagen(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif"
            )
        })
        .unwrap_or(false)
}

/// Elige una imagen aleatoria (determinista dada una `semilla`) dentro de `carpeta`,
/// ignorando symlinks y subcarpetas.
pub fn elegir_imagen_aleatoria(carpeta: &Path, semilla: u64) -> Option<PathBuf> {
    let rd = fs::read_dir(carpeta).ok()?;
    let mut candidatas: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file()) && es_imagen(p))
        .collect();
    if candidatas.is_empty() {
        return None;
    }
    candidatas.sort();
    let idx = (semilla as usize) % candidatas.len();
    candidatas.into_iter().nth(idx)
}

/// Mensajes de bienvenida aleatorios ligeros (desacoplados del núcleo).
pub fn elegir_bienvenida(semilla: u64) -> &'static str {
    const MENSAJES: &[&str] = &[
        "Listo para construir algo genial hoy.",
        "Escritorio cargado. Hardware a salvo.",
        "Un buen tema entra por los ojos; una buena copia salva el día.",
        "Modo creativo activado. Todo es reversible con Gea.",
        "Café listo, compositor afinado.",
    ];
    MENSAJES[(semilla as usize) % MENSAJES.len()]
}

/// Genera un script de hook seguro y opcional (para `.bashrc`/`.zshrc`/autostart del usuario).
/// Nunca se inyecta ni ejecuta automáticamente sin acción explícita del usuario.
pub fn generar_snippet_hook(cfg: &ConfigDiversion) -> String {
    if !cfg.habilitado {
        return "# Hooks de Diversión de Gea desactivados.\n".to_string();
    }
    let mut lineas = vec!["# Hook opcional de Diversión generado por Gea".to_string()];
    if cfg.bienvenida_aleatoria {
        lineas.push(format!("echo \"{}\"", elegir_bienvenida(0)));
    }
    if cfg.fastfetch_tematico {
        let estilo = cfg
            .estilo_fastfetch
            .replace(['"', '\'', ';', '\n', '\r', '`', '$'], "");
        lineas.push(format!(
            "command -v fastfetch >/dev/null && fastfetch # estilo: {estilo}"
        ));
    }
    if cfg.imagen_aleatoria_terminal {
        if let Some(dir) = &cfg.carpeta_imagenes {
            let safe = dir.replace(['"', '\'', ';', '\n', '\r', '`', '$'], "");
            lineas.push(format!(
                "# Carpeta configurada para imagen aleatoria: \"{safe}\""
            ));
        }
    }
    lineas.join("\n") + "\n"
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
        let p = std::env::temp_dir().join(format!("gea-diversion-{n}-{s}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn selecciona_imagen_valida_y_genera_hook_desacoplado() {
        let d = dir_tmp("imgs");
        let imgs = d.join("fotos");
        fs::create_dir_all(&imgs).unwrap();
        fs::write(imgs.join("a.png"), b"1").unwrap();
        fs::write(imgs.join("b.webp"), b"2").unwrap();
        fs::write(imgs.join("notas.txt"), b"x").unwrap();

        let elegida = elegir_imagen_aleatoria(&imgs, 1).unwrap();
        assert_eq!(elegida.file_name().unwrap(), "b.webp");

        let cfg_path = d.join("diversion.json");
        let cfg = ConfigDiversion {
            habilitado: true,
            bienvenida_aleatoria: true,
            fastfetch_tematico: true,
            imagen_aleatoria_terminal: true,
            carpeta_imagenes: Some(imgs.to_string_lossy().into_owned()),
            estilo_fastfetch: "anime".into(),
            widgets_anime: true,
            textos_e_iconos_divertidos: true,
        };
        guardar_en(&cfg_path, &cfg).unwrap();
        assert_eq!(cargar_en(&cfg_path), cfg);
        let snip = generar_snippet_hook(&cfg);
        assert!(snip.contains("fastfetch"));
        assert!(!generar_snippet_hook(&ConfigDiversion::default()).contains("fastfetch"));
        let _ = fs::remove_dir_all(d);
    }
}
