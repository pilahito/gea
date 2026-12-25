//! Identidad de fuentes y clasificación de enlaces. Las páginas externas nunca se clonan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repositorio {
    pub host: String,
    pub ruta: String,
}
fn segmento(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s != "-"
        && s.len() <= 150
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}
pub fn host_https(url: &str) -> Option<&str> {
    let resto = url.strip_prefix("https://")?;
    if url.len() > 2048
        || url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let h = resto.split(['/', '?', '#']).next()?;
    if !h.contains('.')
        || !h
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return None;
    }
    Some(h)
}
pub fn repositorio(url: &str) -> Result<Repositorio, String> {
    let u = url.trim().trim_end_matches('/');
    let h = host_https(u).ok_or("Enlace HTTPS no válido")?;
    let ruta = u
        .strip_prefix("https://")
        .ok_or("Enlace HTTPS no válido")?
        .strip_prefix(h)
        .ok_or("Enlace HTTPS no válido")?
        .strip_prefix('/')
        .ok_or("Falta la ruta")?;
    let ruta = ruta.strip_suffix(".git").unwrap_or(ruta);
    let p: Vec<_> = ruta.split('/').collect();
    let permitido = match h {
        "github.com" | "codeberg.org" => p.len() == 2,
        "gitlab.com" => (2..=10).contains(&p.len()),
        _ => false,
    };
    if !permitido || !p.iter().all(|s| segmento(s)) {
        return Err(
            "Usa la URL raíz de un repositorio público de GitHub, GitLab o Codeberg".into(),
        );
    }
    Ok(Repositorio {
        host: h.into(),
        ruta: ruta.into(),
    })
}
impl Repositorio {
    pub fn url(&self) -> String {
        format!("https://{}/{}", self.host, self.ruta)
    }
    pub fn nombre(&self) -> &str {
        self.ruta.rsplit('/').next().unwrap_or(&self.ruta)
    }
    pub fn identidad(&self) -> String {
        if self.host == "github.com" {
            self.ruta.to_ascii_lowercase()
        } else {
            format!("{}/{}", self.host, self.ruta.to_ascii_lowercase())
        }
    }
    pub fn id(&self) -> String {
        // Mantiene los ID originales de GitHub; los nuevos proveedores tienen prefijo propio.
        self.identidad().replace('/', "-")
    }
}
pub fn identidad_enlace(url: &str) -> Option<String> {
    if let Ok(r) = repositorio(url) {
        Some(r.identidad())
    } else {
        host_https(url).map(|_| url.trim_end_matches('/').to_owned())
    }
}
pub fn etiqueta(url: &str) -> &str {
    match host_https(url) {
        Some("github.com") => "GitHub",
        Some("gitlab.com") => "GitLab",
        Some("codeberg.org") => "Codeberg",
        Some("aur.archlinux.org") => "AUR",
        Some("extensions.gnome.org") => "GNOME Extensions",
        Some("store.kde.org") => "KDE Store",
        Some("www.pling.com") => "Pling",
        Some("flathub.org") => "Flathub",
        Some("lemmy.world") => "Lemmy",
        Some(h) => h,
        None => "Desconocido",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acepta_repositorios_no_paginas() {
        assert_eq!(
            repositorio("https://gitlab.com/grupo/sub/tema.git/")
                .unwrap()
                .url(),
            "https://gitlab.com/grupo/sub/tema"
        );
        assert!(repositorio("https://codeberg.org/a/b").is_ok());
        for u in [
            "https://github.com/a/b/blob/main/x",
            "https://gitlab.com/a/b/-/tree/main",
            "https://github.com/a/..",
            "https://github.com/a/b?x=1",
            "https://github.com@evil.org/a/b",
            "file:///tmp/x",
        ] {
            assert!(repositorio(u).is_err(), "{u}");
        }
    }
    #[test]
    fn fuentes_distintas_no_colisionan() {
        assert_ne!(
            repositorio("https://github.com/a/b").unwrap().identidad(),
            repositorio("https://codeberg.org/a/b").unwrap().identidad()
        );
        assert!(host_https("https://a.org@b.org/x").is_none());
        assert!(host_https("javascript:alert(1)").is_none());
    }
}
