//! Extracción segura de la primera captura válida del `README.md` y caché en
//! `~/.cache/gea/previews/`. No acepta `http://`, `data:`, rutas con `..` ni symlinks,
//! y descarta badges/shields/SVG decorativos.

use crate::origen;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_PREVIEW_BYTES: usize = 8 * 1024 * 1024;

const PATRONES_IGNORAR: &[&str] = &[
    "shields.io",
    "badgen.net",
    "badge",
    "img.shields.io",
    "workflows/",
    "actions/workflows",
    "star-history.com",
    "contrib.rocks",
    "trendshift.io",
    "buymeacoffee",
    "ko-fi.com",
    "paypal.com",
    "avatars.githubusercontent.com",
    "github.com/sponsors",
    "codecov.io",
    "coveralls.io",
    "repology.org",
];

fn es_badge_o_descartable(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if PATRONES_IGNORAR.iter().any(|p| lower.contains(p)) {
        return true;
    }
    let sin_query = lower.split(['?', '#']).next().unwrap_or(&lower);
    sin_query.ends_with(".svg")
}

fn extension_imagen(url: &str) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    let sin_query = lower.split(['?', '#']).next().unwrap_or(&lower);
    if sin_query.ends_with(".png") {
        Some("png")
    } else if sin_query.ends_with(".jpg") || sin_query.ends_with(".jpeg") {
        Some("jpg")
    } else if sin_query.ends_with(".webp") {
        Some("webp")
    } else if sin_query.ends_with(".gif") {
        Some("gif")
    } else {
        None
    }
}

fn es_asset_github(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    l.starts_with("https://github.com/user-attachments/assets/")
        || (l.starts_with("https://github.com/") && l.contains("/assets/"))
}

fn normalizar_ruta_relativa(raw: &str) -> Option<String> {
    let limpia = raw
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches("./")
        .trim_start_matches('/');
    if limpia.is_empty() || limpia.contains(['\\', '\0', '\n', '\r']) {
        return None;
    }
    if limpia.split('/').any(|seg| seg == ".." || seg.is_empty()) {
        return None;
    }
    Some(limpia.to_string())
}

fn resolver_url_imagen(cruda: &str, repo_url: &str, rama: &str) -> Option<String> {
    let u = cruda.trim();
    if u.is_empty() {
        return None;
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("data:")
        || lower.starts_with("javascript:")
        || lower.starts_with("file:")
    {
        return None;
    }
    if u.starts_with("https://") {
        if es_badge_o_descartable(u) {
            return None;
        }
        if extension_imagen(u).is_some() || es_asset_github(u) {
            return Some(u.to_string());
        }
        return None;
    }
    let rel = normalizar_ruta_relativa(u)?;
    if es_badge_o_descartable(&rel) || extension_imagen(&rel).is_none() {
        return None;
    }
    let rama_segura = if rama.is_empty()
        || rama.contains("..")
        || rama.contains(['/', '\\', ' ', '\0', '\n', '\r'])
    {
        "HEAD"
    } else {
        rama
    };
    let repo = origen::repositorio(repo_url).ok()?;
    let url = match repo.host.as_str() {
        "github.com" => format!(
            "https://raw.githubusercontent.com/{}/{rama_segura}/{rel}",
            repo.ruta
        ),
        "gitlab.com" => format!("https://gitlab.com/{}/-/raw/{rama_segura}/{rel}", repo.ruta),
        "codeberg.org" => format!(
            "https://codeberg.org/{}/raw/branch/{rama_segura}/{rel}",
            repo.ruta
        ),
        _ => return None,
    };
    Some(url)
}

fn extraer_candidatos_markdown(markdown: &str) -> Vec<String> {
    let mut salida = Vec::new();
    let bytes = markdown.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Sintaxis Markdown: ![alt](url)
        if bytes[i] == b'!' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            if let Some(cierre_alt) = markdown[i + 2..].find(']') {
                let tras_alt = i + 2 + cierre_alt + 1;
                if markdown.as_bytes().get(tras_alt) == Some(&b'(') {
                    if let Some(cierre_paren) = markdown[tras_alt + 1..].find(')') {
                        let interior = markdown[tras_alt + 1..tras_alt + 1 + cierre_paren].trim();
                        let url = interior
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .trim_matches(['<', '>']);
                        if !url.is_empty() {
                            salida.push(url.to_string());
                        }
                        i = tras_alt + 1 + cierre_paren + 1;
                        continue;
                    }
                }
            }
        }
        // Sintaxis HTML: <img ... src="...">
        if markdown[i..].starts_with("<img") {
            let resto = &markdown[i + 4..];
            if let Some(fin_tag) = resto.find('>') {
                let tag = &resto[..fin_tag];
                if let Some(url) = extraer_atributo_src(tag) {
                    salida.push(url);
                }
                i += 4 + fin_tag + 1;
                continue;
            }
        }
        let step = markdown[i..]
            .chars()
            .next()
            .map(char::len_utf8)
            .unwrap_or(1);
        i += step;
    }

    salida
}

fn extraer_atributo_src(atributos: &str) -> Option<String> {
    let lower = atributos.to_ascii_lowercase();
    let pos = lower.find("src=")?;
    let tras = atributos[pos + 4..].trim_start();
    let (quote, resto) = if let Some(r) = tras.strip_prefix('"') {
        ('"', r)
    } else if let Some(r) = tras.strip_prefix('\'') {
        ('\'', r)
    } else {
        return tras.split_whitespace().next().map(ToString::to_string);
    };
    resto.split(quote).next().map(|s| s.trim().to_string())
}

/// Extrae y normaliza la primera captura de pantalla válida encontrada en un `README.md`.
pub fn extraer_primera_imagen_readme(markdown: &str, repo_url: &str, rama: &str) -> Option<String> {
    for cruda in extraer_candidatos_markdown(markdown) {
        if let Some(url) = resolver_url_imagen(&cruda, repo_url, rama) {
            return Some(url);
        }
    }
    None
}

/// Valida cabecera mágica de imagen (PNG, JPEG, WEBP, GIF) para no cachear páginas HTML/errores.
pub fn detectar_formato_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else {
        None
    }
}

fn id_cache_seguro(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !id.contains("..")
        && !id.starts_with('.')
}

/// Construye la ruta de caché `<dir_cache>/previews/<id>.<ext>` validando el identificador.
pub fn ruta_preview(dir_cache: &Path, id: &str, ext: &str) -> Result<PathBuf, String> {
    if !id_cache_seguro(id) {
        return Err(format!("identificador de preview no seguro: {id}"));
    }
    if !matches!(ext, "png" | "jpg" | "webp" | "gif") {
        return Err(format!("extensión de preview no permitida: {ext}"));
    }
    Ok(dir_cache.join("previews").join(format!("{id}.{ext}")))
}

/// Guarda los bytes de una captura en `<dir_cache>/previews/` de forma atómica tras validar
/// tamaño, formato mágico y ausencia de symlinks.
pub fn guardar_preview(dir_cache: &Path, id: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    if bytes.is_empty() || bytes.len() > MAX_PREVIEW_BYTES {
        return Err("tamaño de captura fuera de límite".into());
    }
    let ext =
        detectar_formato_bytes(bytes).ok_or("el contenido descargado no es una imagen válida")?;
    let destino = ruta_preview(dir_cache, id, ext)?;
    let dir_prev = destino.parent().ok_or("ruta de preview sin padre")?;
    if fs::symlink_metadata(dir_cache).is_ok_and(|m| m.file_type().is_symlink())
        || fs::symlink_metadata(dir_prev).is_ok_and(|m| m.file_type().is_symlink())
        || fs::symlink_metadata(&destino).is_ok_and(|m| m.file_type().is_symlink())
    {
        return Err("se rechaza escribir preview sobre enlace simbólico".into());
    }
    fs::create_dir_all(dir_prev).map_err(|e| e.to_string())?;

    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let temp = dir_prev.join(format!(
        ".gea-prev-{}-{}.tmp",
        std::process::id(),
        CONTADOR.fetch_add(1, Ordering::Relaxed)
    ));
    let res = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&temp, &destino).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&temp);
    }
    res?;
    Ok(destino)
}

/// Busca una miniatura ya cacheada en `<dir_cache>/previews/<id>.<ext>`.
pub fn buscar_en_cache(dir_cache: &Path, id: &str) -> Option<PathBuf> {
    if !id_cache_seguro(id) {
        return None;
    }
    for ext in ["png", "jpg", "webp", "gif"] {
        if let Ok(p) = ruta_preview(dir_cache, id, ext) {
            if fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) {
                return Some(p);
            }
        }
    }
    None
}

/// Genera un identificador de caché estable y seguro a partir de una clave o URL.
pub fn clave_preview(texto: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in texto.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("p-{h:016x}")
}

/// Descarga un `README.md` de GitHub/GitLab/Codeberg (rama `main` o `master`) y extrae su
/// primera captura válida.
pub fn obtener_preview_readme(repo_url: &str) -> Option<String> {
    let repo = origen::repositorio(repo_url).ok()?;
    for rama in ["main", "master"] {
        let raw_readme = match repo.host.as_str() {
            "github.com" => format!(
                "https://raw.githubusercontent.com/{}/{rama}/README.md",
                repo.ruta
            ),
            "gitlab.com" => format!("https://gitlab.com/{}/-/raw/{rama}/README.md", repo.ruta),
            "codeberg.org" => {
                format!(
                    "https://codeberg.org/{}/raw/branch/{rama}/README.md",
                    repo.ruta
                )
            }
            _ => return None,
        };
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "-m",
                "10",
                "--max-filesize",
                "524288",
                "-H",
                "User-Agent: Gea",
                &raw_readme,
            ])
            .output()
            .ok()?;
        if out.status.success() && !out.stdout.is_empty() {
            let md = String::from_utf8_lossy(&out.stdout);
            if let Some(u) = extraer_primera_imagen_readme(&md, repo_url, rama) {
                return Some(u);
            }
        }
    }
    None
}

/// Resuelve y cachea bajo demanda la miniatura de un elemento (directa o vía README).
pub fn obtener_o_descargar(
    dir_cache: &Path,
    clave: &str,
    repo_url: &str,
    preview_url: Option<&str>,
) -> Option<PathBuf> {
    if let Some(hit) = buscar_en_cache(dir_cache, clave) {
        return Some(hit);
    }
    let url = match preview_url {
        Some(u) if u.starts_with("https://") => u.to_string(),
        _ => obtener_preview_readme(repo_url)?,
    };
    let bytes = descargar_preview_con_curl(&url).ok()?;
    guardar_preview(dir_cache, clave, &bytes).ok()
}

/// Elimina las miniaturas cacheadas en `<dir_cache>/previews/` y devuelve cuántas se borraron.
pub fn limpiar_cache(dir_cache: &Path) -> Result<usize, String> {
    let dir_prev = dir_cache.join("previews");
    if !dir_prev.exists() {
        return Ok(0);
    }
    if fs::symlink_metadata(&dir_prev).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("La carpeta de caché de miniaturas es un enlace simbólico.".into());
    }
    let mut n = 0;
    for e in fs::read_dir(&dir_prev)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let p = e.path();
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) {
            fs::remove_file(&p).map_err(|er| er.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// Descarga una captura HTTPS con `curl` respetando el límite de tamaño.
pub fn descargar_preview_con_curl(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("solo se permiten URLs HTTPS para previews".into());
    }
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "-m",
            "20",
            "--max-filesize",
            &MAX_PREVIEW_BYTES.to_string(),
            "-H",
            "User-Agent: Gea",
            url,
        ])
        .output()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if out.stdout.len() > MAX_PREVIEW_BYTES {
        return Err("la captura supera el límite permitido".into());
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ignora_badges_y_resuelve_primera_captura_relativa() {
        let md = r#"
[![CI](https://github.com/u/r/actions/workflows/ci.yml/badge.svg)](https://example.com)
![Stars](https://img.shields.io/github/stars/u/r)
![Banner](./screenshots/desktop.png)
![Otra](./screenshots/second.jpg)
"#;
        assert_eq!(
            extraer_primera_imagen_readme(md, "https://github.com/u/r", "main"),
            Some("https://raw.githubusercontent.com/u/r/main/screenshots/desktop.png".into())
        );
        assert_eq!(
            extraer_primera_imagen_readme(md, "https://gitlab.com/u/r", "main"),
            Some("https://gitlab.com/u/r/-/raw/main/screenshots/desktop.png".into())
        );
        assert_eq!(
            extraer_primera_imagen_readme(md, "https://codeberg.org/u/r", "main"),
            Some("https://codeberg.org/u/r/raw/branch/main/screenshots/desktop.png".into())
        );
    }

    #[test]
    fn soporta_html_img_y_assets_github() {
        let md = r#"<p align="center"><img src="https://github.com/user-attachments/assets/abc-123" width="800"></p>"#;
        assert_eq!(
            extraer_primera_imagen_readme(md, "https://github.com/u/r", "main"),
            Some("https://github.com/user-attachments/assets/abc-123".into())
        );
    }

    #[test]
    fn rechaza_http_y_path_traversal() {
        let md = r#"
![insegura](http://example.com/a.png)
![escape](../../etc/passwd.png)
![data](data:image/png;base64,AAAA)
"#;
        assert_eq!(
            extraer_primera_imagen_readme(md, "https://github.com/u/r", "main"),
            None
        );
    }

    #[test]
    fn guarda_preview_valida_formato_y_rechaza_symlinks() {
        let base = std::env::temp_dir().join(format!("gea-prev-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        // HTML falso rechazado.
        assert!(guardar_preview(&base, "u-r", b"<html>404</html>").is_err());

        // PNG mínimo válido guardado atómicamente.
        let png = b"\x89PNG\r\n\x1a\nfake-png-body";
        let ruta = guardar_preview(&base, "u-r", png).unwrap();
        assert_eq!(ruta, base.join("previews/u-r.png"));
        assert_eq!(fs::read(&ruta).unwrap(), png);

        // ID peligroso rechazado.
        assert!(guardar_preview(&base, "../malo", png).is_err());
        assert_eq!(
            buscar_en_cache(&base, "u-r").as_deref(),
            Some(ruta.as_path())
        );
        assert_eq!(buscar_en_cache(&base, "no-existe"), None);

        // Symlink rechazado.
        #[cfg(unix)]
        {
            let otro = base.join("otro.png");
            fs::write(&otro, png).unwrap();
            let enlace = base.join("previews/sym.png");
            std::os::unix::fs::symlink(&otro, &enlace).unwrap();
            assert!(guardar_preview(&base, "sym", png).is_err());
        }
        assert_eq!(limpiar_cache(&base).unwrap(), 1);
        assert_eq!(buscar_en_cache(&base, "u-r"), None);
        fs::remove_dir_all(base).unwrap();
    }
}
