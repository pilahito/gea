//! Importar un escritorio de la biblioteca: clonar (superficial) y analizar SIN activar nada.
//! El resultado es un informe; el escritorio sigue «no verificado» hasta que el usuario decida.

use crate::compat::{self, Formato};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug)]
pub struct Informe {
    pub ruta_hypr: Option<PathBuf>,
    pub formato: String,
    pub traducidas: usize,
    pub sin_verificar: usize,
    pub validacion: Option<bool>,
    pub tiene_licencia: bool,
}

/// Busca la carpeta con `hyprland.lua` o `hyprland.conf`, la menos profunda (máx. 4 niveles).
pub fn buscar_hypr(raiz: &Path) -> Option<PathBuf> {
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(raiz.to_path_buf(), 0)]);
    while let Some((dir, prof)) = cola.pop_front() {
        if compat::detectar(&dir) != Formato::Vacio {
            return Some(dir);
        }
        if prof >= 4 {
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
    None
}

pub fn clonar(url: &str, destino: &Path) -> Result<(), String> {
    if destino.exists() {
        return Err(format!("{} ya existe", destino.display()));
    }
    let url = crate::origen::repositorio(url)?.url();
    let s = Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_HTTP_LOW_SPEED_LIMIT", "1000")
        .env("GIT_HTTP_LOW_SPEED_TIME", "30")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "protocol.file.allow=never",
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.https.allow=always",
            "-c",
            "http.followRedirects=false",
            "clone",
            "--depth",
            "1",
            "--no-recurse-submodules",
            "-q",
            "--",
            &url,
        ])
        .arg(destino)
        .output()
        .map_err(|e| format!("no se pudo ejecutar git: {e}"))?;
    if s.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&s.stderr).trim().to_string())
    }
}

/// Analiza un repositorio ya descargado. `validar_con_hyprland` ejecuta
/// `Hyprland --verify-config` en un HOME de prueba (nunca la sesión real).
pub fn analizar(raiz: &Path, validar_con_hyprland: bool) -> Informe {
    let tiene_licencia = [
        "LICENSE",
        "LICENSE.md",
        "LICENSE.txt",
        "COPYING",
        "UNLICENSE",
    ]
    .iter()
    .any(|f| raiz.join(f).is_file());
    let Some(hypr) = buscar_hypr(raiz) else {
        return Informe {
            ruta_hypr: None,
            formato: "sin config de Hyprland".into(),
            traducidas: 0,
            sin_verificar: 0,
            validacion: None,
            tiene_licencia,
        };
    };
    match compat::detectar(&hypr) {
        Formato::Lua => Informe {
            validacion: validar_con_hyprland.then(|| compat::validar(&hypr).unwrap_or(false)),
            formato: "Lua (formato actual)".into(),
            ruta_hypr: Some(hypr),
            traducidas: 0,
            sin_verificar: 0,
            tiene_licencia,
        },
        Formato::Hyprlang => {
            let texto = std::fs::read_to_string(hypr.join("hyprland.conf")).unwrap_or_default();
            let r = compat::convertir(&texto);
            Informe {
                formato: "hyprlang antiguo (.conf)".into(),
                ruta_hypr: Some(hypr),
                traducidas: r.traducidas,
                sin_verificar: r.sin_verificar.len(),
                validacion: None,
                tiene_licencia,
            }
        }
        Formato::Vacio => unreachable!("buscar_hypr solo devuelve carpetas con config"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs;

    #[test]
    fn encuentra_la_config_mas_superficial_y_analiza_conf_antiguo() {
        let base = std::env::temp_dir().join(format!("gea-test-{}", std::process::id()));
        let hypr = base.join("dotfiles/.config/hypr");
        fs::create_dir_all(&hypr).unwrap();
        fs::write(
            hypr.join("hyprland.conf"),
            "general {\n gaps_in = 5\n}\nbind = SUPER, Q, killactive\n",
        )
        .unwrap();
        fs::write(base.join("LICENSE"), "MIT").unwrap();
        assert_eq!(buscar_hypr(&base).unwrap(), hypr);
        let inf = analizar(&base, false);
        assert_eq!(inf.traducidas, 1);
        assert_eq!(inf.sin_verificar, 1);
        assert!(inf.tiene_licencia);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn repo_sin_hyprland_se_informa_sin_inventar() {
        let base = std::env::temp_dir().join(format!("gea-vacio-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let inf = analizar(&base, false);
        assert!(inf.ruta_hypr.is_none());
        let _ = fs::remove_dir_all(&base);
    }
}
