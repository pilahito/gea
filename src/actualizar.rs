//! `gea update`: trae la última versión publicada en GitHub, la comprueba antes de ponerla y
//! guarda la anterior para poder volver.

use crate::{idioma::dos, rutas, sha256};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const API: &str = "https://api.github.com/repos/pilahito/gea/releases/latest";
const ACTUAL: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub numero: String,
    paquete: String,
    sumas: String,
}

/// «v1.4.0» → [1, 4, 0]. Una versión de pruebas («1.4.0-rc1») no vale.
fn partes(v: &str) -> Option<Vec<u32>> {
    let p: Option<Vec<u32>> = v
        .trim_start_matches('v')
        .split('.')
        .map(|n| n.parse().ok())
        .collect();
    p.filter(|p| p.len() == 3)
}

fn es_nueva(publicada: &str, actual: &str) -> bool {
    matches!((partes(publicada), partes(actual)), (Some(a), Some(b)) if a > b)
}

fn leer_version(v: &serde_json::Value) -> Option<Version> {
    let tag = v["tag_name"].as_str()?;
    partes(tag)?;
    let enlace = |f: &dyn Fn(&str) -> bool| {
        v["assets"].as_array()?.iter().find_map(|a| {
            let url = a["browser_download_url"].as_str()?;
            (f(a["name"].as_str()?)
                && url.starts_with("https://github.com/pilahito/gea/releases/download/"))
            .then(|| url.to_string())
        })
    };
    let sufijo = format!("-{}.tar.gz", std::env::consts::ARCH);
    Some(Version {
        numero: tag.trim_start_matches('v').into(),
        paquete: enlace(&|n| n.ends_with(&sufijo))?,
        sumas: enlace(&|n| n == "SHA256SUMS.txt")?,
    })
}

fn curl(url: &str, destino: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--proto", "=https", "--connect-timeout", "8"])
        .args(["--max-time", "180", "-A", "gea"]);
    if let Some(d) = destino {
        c.arg("-o").arg(d);
    }
    let o = c
        .arg(url)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(o.stdout)
    } else {
        Err(dos(
            "No he podido conectar con GitHub.",
            "I could not reach GitHub.",
        )
        .into())
    }
}

fn ultima() -> Result<Version, String> {
    let v: serde_json::Value =
        serde_json::from_slice(&curl(API, None)?).map_err(|e| e.to_string())?;
    leer_version(&v).ok_or_else(|| {
        dos(
            "La última versión no trae un programa para este equipo.",
            "The latest release has no build for this computer.",
        )
        .into()
    })
}

/// Huella publicada para un archivo del paquete.
fn suma<'a>(sumas: &'a str, acaba_en: &str) -> Option<&'a str> {
    sumas.lines().find_map(|l| {
        let (h, n) = l.split_once(char::is_whitespace)?;
        (n.trim().trim_start_matches('*').ends_with(acaba_en) && h.len() == 64).then_some(h)
    })
}

fn dir_versiones() -> PathBuf {
    rutas::dir_datos().join("versiones")
}

/// Cambia el programa de una vez: nunca queda a medias.
fn poner(nuevo: &Path, destino: &Path) -> Result<(), String> {
    let tmp = destino.with_extension("nuevo");
    fs::copy(nuevo, &tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    fs::rename(&tmp, destino).map_err(|e| e.to_string())
}

/// Versión que dice tener un programa; de paso se ve que arranca en este sistema.
fn version_de(p: &Path) -> Option<String> {
    let o = Command::new(p).arg("--version").output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).into_owned();
    o.status
        .success()
        .then(|| {
            t.split_whitespace()
                .find(|x| partes(x).is_some())
                .map(|x| x.trim_start_matches('v').to_string())
        })
        .flatten()
}

fn instalar(v: &Version, exe: &Path) -> Result<(), String> {
    if !exe.starts_with(std::env::var_os("HOME").unwrap_or_default()) {
        return Err(dos(
            "Gea está instalada con el gestor de paquetes: actualízala con el sistema.",
            "Gea was installed by your package manager: update it with the system.",
        )
        .into());
    }
    let d = rutas::dir_cache().join(format!("actualizar-{}", std::process::id()));
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let r = (|| {
        let paquete = d.join("gea.tar.gz");
        curl(&v.paquete, Some(&paquete))?;
        let sumas = String::from_utf8_lossy(&curl(&v.sumas, None)?).into_owned();
        let mala = || {
            dos(
                "La descarga no coincide con la publicada. No he cambiado nada.",
                "The download does not match the release. Nothing was changed.",
            )
            .to_string()
        };
        let igual = |p: &Path, acaba: &str| -> Result<(), String> {
            let real = sha256::sha256_bytes(&fs::read(p).map_err(|e| e.to_string())?);
            (suma(&sumas, acaba) == Some(real.as_str()))
                .then_some(())
                .ok_or_else(mala)
        };
        igual(&paquete, ".tar.gz")?;
        let ok = Command::new("tar")
            .arg("-xzf")
            .arg(&paquete)
            .arg("-C")
            .arg(&d)
            .args(["--strip-components=1", "--no-same-owner"])
            .status()
            .is_ok_and(|s| s.success());
        let nuevo = d.join("gea");
        if !ok || !fs::symlink_metadata(&nuevo).is_ok_and(|m| m.is_file()) {
            return Err(mala());
        }
        igual(&nuevo, "/gea")?;
        if version_de(&nuevo).as_deref() != Some(v.numero.as_str()) {
            return Err(dos(
                "La versión nueva no arranca en este equipo. No he cambiado nada.",
                "The new version does not run on this computer. Nothing was changed.",
            )
            .to_string());
        }
        fs::create_dir_all(dir_versiones()).map_err(|e| e.to_string())?;
        fs::copy(exe, dir_versiones().join("anterior")).map_err(|e| e.to_string())?;
        poner(&nuevo, exe)
    })();
    let _ = fs::remove_dir_all(&d);
    r
}

fn volver(exe: &Path) -> Result<(), String> {
    let a = dir_versiones().join("anterior");
    if !a.is_file() {
        return Err(dos(
            "No hay una versión anterior guardada.",
            "There is no previous version saved.",
        )
        .into());
    }
    // Se intercambian: «volver» otra vez deshace la vuelta.
    let ahora = dir_versiones().join("actual");
    fs::copy(exe, &ahora).map_err(|e| e.to_string())?;
    poner(&a, exe)?;
    fs::rename(ahora, a).map_err(|e| e.to_string())
}

fn ruta_avisar() -> PathBuf {
    rutas::dir_config().join("no-avisar-actualizaciones")
}

/// Una vez al día como mucho, la versión nueva que haya.
pub fn novedad_del_dia() -> Option<String> {
    if ruta_avisar().exists() {
        return None;
    }
    let marca = rutas::dir_cache().join("actualizar-mirado");
    let reciente = fs::metadata(&marca)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d.as_secs() < 20 * 3600);
    if reciente {
        return None;
    }
    let v = ultima().ok()?;
    let _ = fs::create_dir_all(rutas::dir_cache());
    let _ = fs::write(marca, "");
    es_nueva(&v.numero, ACTUAL).then_some(v.numero)
}

pub fn orden(a: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] | ["check"] => {
            let v = ultima()?;
            if es_nueva(&v.numero, ACTUAL) {
                println!(
                    "Gea {} → {}. {}",
                    ACTUAL,
                    v.numero,
                    dos(
                        "Para ponerla: gea update install",
                        "To install it: gea update install"
                    )
                );
            } else {
                println!("Gea {ACTUAL}. {}", dos("Es la última.", "Up to date."));
            }
            Ok(())
        }
        ["install", resto @ ..] => {
            let v = ultima()?;
            if !es_nueva(&v.numero, ACTUAL) && resto != ["--force"] {
                println!("Gea {ACTUAL}. {}", dos("Es la última.", "Up to date."));
                return Ok(());
            }
            instalar(&v, &exe)?;
            println!(
                "{} {}. {}",
                dos("Instalada Gea", "Installed Gea"),
                v.numero,
                dos(
                    "Si algo va mal: gea update back",
                    "If anything goes wrong: gea update back"
                )
            );
            Ok(())
        }
        ["back"] => {
            volver(&exe)?;
            println!(
                "{} {}",
                dos("Has vuelto a Gea", "Back to Gea"),
                version_de(&exe).unwrap_or_default()
            );
            Ok(())
        }
        ["notify", "on"] => match fs::remove_file(ruta_avisar()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
        ["notify", "off"] => fs::write(ruta_avisar(), "").map_err(|e| e.to_string()),
        _ => Err("gea update [check|install|back|notify on|off]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones_por_numero() {
        assert!(es_nueva("v1.10.0", "1.9.9"));
        assert!(!es_nueva("v1.3.0", "1.3.0"));
        assert!(!es_nueva("v1.2.9", "1.3.0"));
        assert!(!es_nueva("v2.0.0-rc1", "1.3.0"));
    }

    #[test]
    fn solo_acepta_enlaces_del_repositorio() {
        let v = |base: &str| {
            let n = format!("gea-v1.4.0-{}.tar.gz", std::env::consts::ARCH);
            serde_json::json!({"tag_name": "v1.4.0", "assets": [
                {"name": n, "browser_download_url": format!("{base}/v1.4.0/{n}")},
                {"name": "SHA256SUMS.txt", "browser_download_url": format!("{base}/v1.4.0/SHA256SUMS.txt")}
            ]})
        };
        assert!(leer_version(&v("https://github.com/pilahito/gea/releases/download")).is_some());
        assert!(leer_version(&v("https://example.com/gea")).is_none());
    }

    #[test]
    fn encuentra_la_huella_de_cada_archivo() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let t = format!("{a}  gea-v1.4.0-x86_64.tar.gz\n{b}  gea-v1.4.0-x86_64/gea\n");
        assert_eq!(suma(&t, ".tar.gz"), Some(a.as_str()));
        assert_eq!(suma(&t, "/gea"), Some(b.as_str()));
        assert_eq!(suma("corta  x/gea", "/gea"), None);
    }

    #[test]
    fn poner_cambia_el_programa_de_una_vez() {
        let d = std::env::temp_dir().join(format!("gea-poner-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("nuevo-gea"), d.join("gea"));
        fs::write(&a, "nuevo").unwrap();
        fs::write(&b, "viejo").unwrap();
        poner(&a, &b).unwrap();
        assert_eq!(fs::read_to_string(&b).unwrap(), "nuevo");
        assert_eq!(
            fs::metadata(&b).unwrap().permissions().mode() & 0o777,
            0o755
        );
        fs::remove_dir_all(&d).unwrap();
    }
}
