//! Biblioteca: conservar referencias no equivale a descargar, ni descargar equivale a aplicar.
use crate::biblioteca::{self, Entrada};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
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

/// Comprueba que `ruta` y `ruta/.git` sean directorios reales (sin enlaces simbólicos).
pub fn validar_repo_local(ruta: &Path) -> Result<(), String> {
    if ruta
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("ruta de repositorio con traversal no permitida".into());
    }
    let meta =
        fs::symlink_metadata(ruta).map_err(|_| "El repositorio local no existe.".to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("El repositorio local no es un directorio real (symlink rechazado).".into());
    }
    let git_dir = ruta.join(".git");
    let meta_git = fs::symlink_metadata(&git_dir)
        .map_err(|_| "La carpeta no es un repositorio Git válido.".to_string())?;
    if meta_git.file_type().is_symlink() || !meta_git.is_dir() {
        return Err("La carpeta .git no es válida (symlink rechazado).".into());
    }
    Ok(())
}

fn ejecutar_git(ruta: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(ruta)
        .args(args)
        .output()
        .map_err(|e| format!("no se pudo ejecutar git: {e}"))
}

/// Hace `git fetch --quiet` y cuenta cuántos commits hay por detrás en el remoto,
/// sin modificar los archivos del árbol de trabajo.
pub fn commits_pendientes(ruta: &Path) -> Result<u64, String> {
    validar_repo_local(ruta)?;
    let fetch = ejecutar_git(ruta, &["fetch", "--quiet"])?;
    if !fetch.status.success() {
        let err = String::from_utf8_lossy(&fetch.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "git fetch falló".into()
        } else {
            err
        });
    }
    let rango_upstream = ejecutar_git(ruta, &["rev-list", "--count", "HEAD..@{u}"])?;
    let salida = if rango_upstream.status.success() {
        rango_upstream
    } else {
        let sym = ejecutar_git(
            ruta,
            &[
                "symbolic-ref",
                "--quiet",
                "--short",
                "refs/remotes/origin/HEAD",
            ],
        )?;
        if !sym.status.success() {
            return Err("el repositorio no tiene rama remota de seguimiento".into());
        }
        let rama = String::from_utf8_lossy(&sym.stdout).trim().to_string();
        let rango = format!("HEAD..{rama}");
        let res = ejecutar_git(ruta, &["rev-list", "--count", &rango])?;
        if !res.status.success() {
            return Err("no se pudo comparar con la rama remota".into());
        }
        res
    };
    let n = String::from_utf8_lossy(&salida.stdout)
        .trim()
        .parse::<u64>()
        .map_err(|_| "conteo de commits inválido".to_string())?;
    Ok(n)
}

/// Busca actualizaciones (commits pendientes) en todos los repos clonados en `dir_repos`.
pub fn buscar_actualizaciones_en(dir_repos: &Path, entradas: &[Entrada]) -> Vec<(String, u64)> {
    let mut resultados = Vec::new();
    for e in entradas {
        if e.id.is_empty()
            || e.id == "."
            || e.id == ".."
            || !e
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        {
            continue;
        }
        let ruta = dir_repos.join(&e.id);
        if validar_repo_local(&ruta).is_err() {
            continue;
        }
        if let Ok(n) = commits_pendientes(&ruta) {
            if n > 0 {
                resultados.push((e.id.clone(), n));
            }
        }
    }
    resultados
}

/// Busca actualizaciones para las entradas descargadas de la biblioteca del usuario.
pub fn buscar_actualizaciones(entradas: &[Entrada]) -> Vec<(String, u64)> {
    let Ok(dir_repos) = biblioteca::ruta_datos()
        .parent()
        .map(|p| p.join("repos"))
        .ok_or(())
    else {
        return Vec::new();
    };
    buscar_actualizaciones_en(&dir_repos, entradas)
}

/// Actualiza un repositorio local con `git pull --ff-only`, rechazando symlinks o cambios locales sucios.
pub fn actualizar_repo_en(ruta: &Path) -> Result<String, String> {
    validar_repo_local(ruta)?;
    let status = ejecutar_git(ruta, &["status", "--porcelain"])?;
    if !status.status.success() {
        return Err("no se pudo comprobar el estado de git".into());
    }
    if !String::from_utf8_lossy(&status.stdout).trim().is_empty() {
        return Err("El repositorio tiene cambios locales sin guardar; no se actualizará.".into());
    }
    let pull = ejecutar_git(ruta, &["pull", "--ff-only"])?;
    if !pull.status.success() {
        let err = String::from_utf8_lossy(&pull.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "git pull --ff-only falló".into()
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&pull.stdout).trim().to_string())
}

/// Actualiza el repositorio local asociado a una entrada de Biblioteca.
pub fn actualizar_repo(e: &Entrada) -> Result<String, String> {
    let ruta = repo(e)?;
    actualizar_repo_en(&ruta)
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

#[cfg(test)]
mod pruebas {
    use super::*;

    fn git_ok(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("git debe estar instalado");
        assert!(
            out.status.success(),
            "git {:?} falló: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn detecta_commits_actualiza_ff_y_rechaza_sucio_o_symlink() {
        let base = std::env::temp_dir().join(format!("gea-galeria-upd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let bare = base.join("remoto.git");
        let autor = base.join("autor");
        let repos = base.join("repos");
        fs::create_dir_all(&repos).unwrap();

        git_ok(&base, &["init", "--bare", bare.to_str().unwrap()]);
        git_ok(
            &base,
            &["clone", bare.to_str().unwrap(), autor.to_str().unwrap()],
        );
        git_ok(&autor, &["config", "user.name", "Test"]);
        git_ok(&autor, &["config", "user.email", "test@local"]);
        fs::write(autor.join("README.md"), "v1\n").unwrap();
        git_ok(&autor, &["add", "README.md"]);
        git_ok(&autor, &["commit", "-m", "v1"]);
        git_ok(&autor, &["push", "origin", "HEAD"]);

        let clon = repos.join("demo");
        git_ok(
            &repos,
            &["clone", bare.to_str().unwrap(), clon.to_str().unwrap()],
        );

        let entrada = Entrada {
            id: "demo".into(),
            nombre: "demo".into(),
            url: "https://github.com/test/demo".into(),
            perfil: None,
            verificado: false,
            favorito: false,
        };
        assert!(buscar_actualizaciones_en(&repos, std::slice::from_ref(&entrada)).is_empty());

        // Nuevo commit en remoto: fetch detecta 1 commit sin tocar el working tree.
        fs::write(autor.join("README.md"), "v2\n").unwrap();
        git_ok(&autor, &["commit", "-am", "v2"]);
        git_ok(&autor, &["push", "origin", "HEAD"]);

        let upd = buscar_actualizaciones_en(&repos, std::slice::from_ref(&entrada));
        assert_eq!(upd, vec![("demo".to_string(), 1)]);
        assert_eq!(fs::read_to_string(clon.join("README.md")).unwrap(), "v1\n");

        // Repo sucio: actualizar_repo_en rechaza sin tocar nada.
        fs::write(clon.join("local.txt"), "sin commit").unwrap();
        assert!(actualizar_repo_en(&clon).is_err());
        fs::remove_file(clon.join("local.txt")).unwrap();

        // Repo limpio: pull --ff-only actualiza a v2 y deja 0 pendientes.
        actualizar_repo_en(&clon).unwrap();
        assert_eq!(fs::read_to_string(clon.join("README.md")).unwrap(), "v2\n");
        assert!(buscar_actualizaciones_en(&repos, &[entrada]).is_empty());

        // Symlink rechazado.
        #[cfg(unix)]
        {
            let link = base.join("link-repo");
            std::os::unix::fs::symlink(&clon, &link).unwrap();
            assert!(validar_repo_local(&link).is_err());
            assert!(actualizar_repo_en(&link).is_err());
        }

        fs::remove_dir_all(base).unwrap();
    }
}
