//! Captura de pantalla propia: la misma tecla y el mismo resultado con cualquier tema.
//! Guarda en Imágenes/Capturas y deja la imagen lista para pegar.

use crate::{idioma::dos, preview, rutas};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// Se arrastra una zona o se pulsa una ventana.
    Zona,
    /// Todas las pantallas.
    Todo,
}

pub fn disponible() -> bool {
    ["grim", "slurp", "wl-copy"].iter().all(|p| en_path(p))
}

fn en_path(p: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|d| d.join(p).is_file()))
}

/// Carpeta Imágenes del usuario según `user-dirs.dirs`.
fn imagenes() -> PathBuf {
    let casa = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| casa.join(".config"));
    fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let v = l
                    .trim()
                    .strip_prefix("XDG_PICTURES_DIR=")?
                    .trim_matches('"');
                Some(match v.strip_prefix("$HOME/") {
                    Some(r) => casa.join(r),
                    None => PathBuf::from(v),
                })
            })
        })
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| casa.join("Pictures"))
}

/// Cajas de las ventanas a la vista, para elegir una con un clic.
fn cajas(clientes: &serde_json::Value, monitores: &serde_json::Value) -> String {
    let visibles: Vec<i64> = monitores
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|m| {
            let especial = m["specialWorkspace"]["id"].as_i64().filter(|i| *i != 0);
            [m["activeWorkspace"]["id"].as_i64(), especial]
        })
        .flatten()
        .collect();
    clientes
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| {
            c["hidden"] != true
                && c["workspace"]["id"]
                    .as_i64()
                    .is_some_and(|i| visibles.contains(&i))
        })
        .filter_map(|c| {
            Some(format!(
                "{},{} {}x{}\n",
                c["at"][0].as_i64()?,
                c["at"][1].as_i64()?,
                c["size"][0].as_i64()?,
                c["size"][1].as_i64()?
            ))
        })
        .collect()
}

fn consulta(que: &str) -> serde_json::Value {
    preview::hyprland_enviar(&format!("j/{que}"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Congela la imagen mientras se elige; se descongela al soltarlo.
struct Congelada(Option<Child>);

impl Congelada {
    fn nueva() -> Self {
        let p = en_path("hyprpicker")
            .then(|| {
                Command::new("hyprpicker")
                    .args(["-r", "-z"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()
            })
            .flatten();
        if p.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Congelada(p)
    }
}

impl Drop for Congelada {
    fn drop(&mut self) {
        if let Some(p) = &mut self.0 {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}

/// `None` si se cancela con Escape.
fn elegir() -> Result<Option<String>, String> {
    let mut p = Command::new("slurp")
        .args(["-d", "-b", "00000066", "-c", "ffffffff", "-w", "2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut e) = p.stdin.take() {
        let _ = e.write_all(cajas(&consulta("clients"), &consulta("monitors")).as_bytes());
    }
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    let zona = String::from_utf8_lossy(&o.stdout).trim().to_string();
    Ok((o.status.success() && !zona.is_empty()).then_some(zona))
}

/// Hace la captura y devuelve el archivo, o `None` si se canceló.
pub fn hacer(modo: Modo) -> Result<Option<PathBuf>, String> {
    if !disponible() {
        return Err(dos(
            "Para hacer capturas instala grim, slurp y wl-clipboard.",
            "Install grim, slurp and wl-clipboard to take screenshots.",
        )
        .into());
    }
    // Pulsar dos veces la tecla no debe abrir dos selecciones.
    fs::create_dir_all(rutas::dir_cache()).map_err(|e| e.to_string())?;
    let cerrojo =
        fs::File::create(rutas::dir_cache().join("captura.lock")).map_err(|e| e.to_string())?;
    if cerrojo.try_lock().is_err() {
        return Ok(None);
    }
    let dir = imagenes().join(dos("Capturas", "Screenshots"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let fecha = Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()
        .map_err(|e| e.to_string())?;
    let archivo = dir.join(format!(
        "{}.png",
        String::from_utf8_lossy(&fecha.stdout).trim()
    ));
    let mut grim = Command::new("grim");
    let congelada = (modo == Modo::Zona).then(Congelada::nueva);
    if modo == Modo::Zona {
        let Some(zona) = elegir()? else {
            return Ok(None);
        };
        grim.arg("-g").arg(zona);
    }
    let bien = grim
        .arg(&archivo)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    drop(congelada);
    if !bien {
        return Err(dos("No se pudo hacer la captura.", "Screenshot failed.").into());
    }
    copiar(&archivo)?;
    avisar(&archivo);
    Ok(Some(archivo))
}

fn copiar(archivo: &Path) -> Result<(), String> {
    Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(fs::File::open(archivo).map_err(|e| e.to_string())?)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())
        .map(|_| ())
}

fn avisar(archivo: &Path) {
    let _ = Command::new("notify-send")
        .args(["-a", "Gea", "-t", "4000", "-i"])
        .arg(archivo)
        .arg(dos(
            "Captura guardada y copiada",
            "Screenshot saved and copied",
        ))
        .arg(archivo)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ofrece_solo_las_ventanas_a_la_vista() {
        let m = serde_json::json!([{"activeWorkspace":{"id":1},"specialWorkspace":{"id":0}}]);
        let c = serde_json::json!([
            {"at":[10,20],"size":[300,200],"hidden":false,"workspace":{"id":1}},
            {"at":[0,0],"size":[1,1],"hidden":false,"workspace":{"id":2}},
            {"at":[0,0],"size":[1,1],"hidden":true,"workspace":{"id":1}}
        ]);
        assert_eq!(cajas(&c, &m), "10,20 300x200\n");
        assert_eq!(
            cajas(&serde_json::Value::Null, &serde_json::Value::Null),
            ""
        );
    }
}
