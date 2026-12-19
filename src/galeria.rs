//! Biblioteca: conservar referencias no equivale a descargar, ni descargar equivale a aplicar.
use crate::biblioteca::{self, Entrada};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
static ESCRITURA: Mutex<()> = Mutex::new(());

pub fn guardar_url(url: &str, favorito: bool) -> Result<Entrada, String> {
    let repositorio = crate::origen::repositorio(url).ok();
    let url = if let Some(r) = &repositorio {
        r.url()
    } else {
        crate::origen::host_https(url).ok_or("Enlace HTTPS no válido")?;
        url.trim_end_matches('/').to_owned()
    };
    let identidad = crate::origen::identidad_enlace(&url);
    let _guardia = ESCRITURA.lock().map_err(|_| "biblioteca ocupada")?;
    let ruta = biblioteca::ruta_datos();
    let mut lib = biblioteca::cargar(&ruta)?;
    if let Some(e) = lib
        .entradas
        .iter_mut()
        .find(|e| crate::origen::identidad_enlace(&e.url) == identidad)
    {
        e.favorito |= favorito;
        let e = e.clone();
        biblioteca::guardar(&ruta, &lib)?;
        return Ok(e);
    }
    let mut e = Entrada {
        id: repositorio
            .as_ref()
            .map(|r| r.id())
            .unwrap_or_else(|| format!("enlace-{:016x}", hash_enlace(&url))),
        nombre: repositorio
            .as_ref()
            .map(|r| r.nombre().to_owned())
            .unwrap_or_else(|| url.clone()),
        url,
        perfil: None,
        verificado: false,
        favorito,
    };
    let id = e.id.clone();
    let mut n = 2;
    while lib.entradas.iter().any(|anterior| anterior.id == e.id) {
        e.id = format!("{id}-{n}");
        n += 1;
    }
    lib.entradas.push(e.clone());
    biblioteca::guardar(&ruta, &lib)?;
    Ok(e)
}
fn hash_enlace(url: &str) -> u64 {
    url.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
pub fn repo(e: &Entrada) -> Result<PathBuf, String> {
    if e.id.is_empty()
        || e.id == "."
        || e.id == ".."
        || !e
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    {
        return Err("Identificador no válido".into());
    }
    Ok(biblioteca::ruta_datos()
        .parent()
        .ok_or("sin ruta de biblioteca")?
        .join("repos")
        .join(&e.id))
}
pub fn descargado(e: &Entrada) -> bool {
    repo(e).ok().is_some_and(|p| {
        fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir())
            && fs::symlink_metadata(p.join(".git")).is_ok_and(|m| m.is_dir())
    })
}
pub fn descargar(url: &str) -> Result<Entrada, String> {
    let url = crate::origen::repositorio(url)?.url();
    let e = guardar_url(&url, false)?;
    let destino = repo(&e)?;
    if descargado(&e) {
        return Ok(e);
    }
    if fs::symlink_metadata(&destino).is_ok() {
        return Err("Ya existe una carpeta no reconocida; no se sustituirá.".into());
    }
    let padre = destino.parent().ok_or("sin directorio de repositorios")?;
    fs::create_dir_all(padre).map_err(|e| e.to_string())?;
    // Reserva única para que las descargas simultáneas no se pisan.
    let temp = padre.join(format!(".gea-descarga-{}-{}", e.id, std::process::id()));
    fs::create_dir(&temp).map_err(|e| e.to_string())?;
    let sub = temp.join("contenido");
    let r = crate::importar::clonar(&e.url, &sub).and_then(|_| {
        if fs::symlink_metadata(&destino).is_ok() {
            return Err("La descarga ya existe".into());
        }
        fs::rename(&sub, &destino).map_err(|e| e.to_string())
    });
    let _ = fs::remove_dir_all(&temp);
    r?;
    Ok(e)
}
pub fn marcar_favorito(id: &str, valor: bool) -> Result<(), String> {
    let _guardia = ESCRITURA.lock().map_err(|_| "biblioteca ocupada")?;
    let ruta = biblioteca::ruta_datos();
    let mut l = biblioteca::cargar(&ruta)?;
    let entrada = l
        .entradas
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or("No está en la biblioteca")?;
    entrada.favorito = valor;
    biblioteca::guardar(&ruta, &l)
}
/// Elige únicamente una captura local con nombre explícito, sin seguir enlaces ni decodificarla.
pub fn captura(repo: &Path) -> Option<PathBuf> {
    let mut pendientes = vec![(repo.to_path_buf(), 0)];
    let mut vistos = 0;
    while let Some((dir, d)) = pendientes.pop() {
        let Ok(rd) = fs::read_dir(dir) else { continue };
        for e in rd.filter_map(Result::ok) {
            vistos += 1;
            if vistos > 3000 {
                return None;
            }
            let Ok(tipo) = e.file_type() else { continue };
            let nombre = e.file_name().to_string_lossy().to_lowercase();
            if tipo.is_dir() && d < 3 && nombre != ".git" {
                pendientes.push((e.path(), d + 1));
            }
            if !tipo.is_file() {
                continue;
            }
            let extension = e
                .path()
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_lowercase();
            let visual = nombre.contains("screenshot")
                || nombre.contains("preview")
                || nombre.contains("rice")
                || e.path()
                    .parent()
                    .and_then(|p| p.file_name())
                    .is_some_and(|n| n == "screenshots");
            if visual
                && matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp")
                && e.metadata().is_ok_and(|m| m.len() <= 12 * 1024 * 1024)
            {
                return Some(e.path());
            }
        }
    }
    None
}
