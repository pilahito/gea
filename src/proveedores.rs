//! Adaptadores de catálogo: cada API se normaliza al mismo candidato, sin ejecutar código.
use crate::{
    descubrir::{self, Candidato},
    origen,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fuente {
    GitHub,
    GitLab,
    Codeberg,
    Aur,
}
pub const FUENTES: &[Fuente] = &[
    Fuente::GitHub,
    Fuente::GitLab,
    Fuente::Codeberg,
    Fuente::Aur,
];
impl Fuente {
    pub fn id(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
            Self::Codeberg => "codeberg",
            Self::Aur => "aur",
        }
    }
    pub fn nombre(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
            Self::Codeberg => "Codeberg",
            Self::Aur => "AUR",
        }
    }
    pub fn host(self) -> &'static str {
        match self {
            Self::GitHub => "github.com",
            Self::GitLab => "gitlab.com",
            Self::Codeberg => "codeberg.org",
            Self::Aur => "aur.archlinux.org",
        }
    }
    pub fn url(self, consulta: &str, clave: &str, pagina: u32) -> String {
        let q = codificar(if self == Self::GitHub {
            consulta
        } else {
            palabra(clave)
        });
        match self {
            Self::GitHub=>format!("https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=24&page={pagina}"),
            Self::GitLab=>format!("https://gitlab.com/api/v4/projects?search={q}&visibility=public&archived=false&simple=true&order_by=star_count&sort=desc&per_page=24&page={pagina}"),
            Self::Codeberg=>format!("https://codeberg.org/api/v1/repos/search?q={q}&includeDesc=true&archived=false&limit=24&page={pagina}"),
            Self::Aur=>format!("https://aur.archlinux.org/rpc/v5/search/{q}?by=name-desc"),
        }
    }
    pub fn parsear(self, json: &str) -> Result<Vec<Candidato>, String> {
        if self == Self::GitHub {
            return Ok(descubrir::parsear_busqueda(json)?
                .into_iter()
                .filter(|c| origen::repositorio(&c.url).is_ok_and(|r| r.host == self.host()))
                .map(acotar)
                .collect());
        }
        let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let a = match self {
            Self::GitLab => v.as_array(),
            Self::Codeberg => v["data"].as_array(),
            Self::Aur => v["results"].as_array(),
            _ => None,
        }
        .ok_or("Respuesta de catálogo no reconocida")?;
        let mut salida = Vec::new();
        for i in a.iter().take(5000) {
            if i["private"].as_bool() == Some(true) || i["archived"].as_bool() == Some(true) {
                continue;
            }
            let (nombre, url, desc, votos, licencia) = match self {
                Self::GitLab => (
                    i["path_with_namespace"].as_str(),
                    i["web_url"].as_str().map(str::to_owned),
                    i["description"].as_str(),
                    i["star_count"].as_u64(),
                    None,
                ),
                Self::Codeberg => (
                    i["full_name"].as_str(),
                    i["html_url"].as_str().map(str::to_owned),
                    i["description"].as_str(),
                    i["stars_count"].as_u64(),
                    None,
                ),
                Self::Aur => {
                    let n = i["Name"].as_str();
                    let url = n
                        .filter(|n| {
                            !n.is_empty()
                                && n.bytes().all(|b| {
                                    b.is_ascii_alphanumeric()
                                        || matches!(b, b'_' | b'.' | b'-' | b'+')
                                })
                        })
                        .map(|n| format!("https://aur.archlinux.org/packages/{n}"));
                    (
                        n,
                        url,
                        i["Description"].as_str(),
                        i["NumVotes"].as_u64(),
                        i["License"]
                            .as_array()
                            .and_then(|a| a.first())
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    )
                }
                _ => unreachable!(),
            };
            let (Some(n), Some(u)) = (nombre, url) else {
                continue;
            };
            if origen::host_https(&u) != Some(self.host()) {
                continue;
            }
            if self != Self::Aur && origen::repositorio(&u).is_err() {
                continue;
            }
            salida.push(acotar(Candidato {
                id: format!("{}:{n}", self.id()),
                nombre_completo: n.into(),
                url: u,
                descripcion: desc.unwrap_or("").into(),
                estrellas: votos.unwrap_or(0),
                licencia,
            }));
        }
        salida.sort_by_key(|c| std::cmp::Reverse(c.estrellas));
        salida.truncate(24);
        Ok(salida)
    }
}
fn palabra(c: &str) -> &str {
    match c {
        "wayland" => "wayland",
        "x11" => "i3",
        "shells" => "quickshell",
        "widgets" => "widget",
        "temas" => "gtk-theme",
        "qt" => "kvantum",
        "iconos" => "icon-theme",
        "cursores" => "cursor",
        "docks" => "dock",
        "lanzadores" => "launcher",
        "fondos" => "wallpaper",
        "bloqueo" => "lockscreen",
        "inicio" => "sddm",
        "terminal" => "dotfiles",
        "fuentes" => "font",
        "mascotas" => "desktop-pet",
        "ia" => "gemini",
        "animaciones" => "wallpaper",
        "notificaciones" => "notification",
        "audio" => "visualizer",
        "extensiones" => "extension",
        "efectos" => "compositor",
        "gestores" => "file-manager",
        "navegadores" => "firefox-theme",
        "conky" => "conky",
        "plymouth" => "plymouth",
        "grub" => "grub-theme",
        "automatizacion" => "dotfiles",
        "barras" => "waybar",
        "ratos" => "mouse-theme",
        "calendarios" => "calendar",
        "productividad" => "launcher",
        "accesibilidad" => "accessibility",
        _ => c,
    }
}
fn codificar(q: &str) -> String {
    q.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn acotar(mut c: Candidato) -> Candidato {
    c.id = c.id.chars().take(250).collect();
    c.nombre_completo = c
        .nombre_completo
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    c.descripcion = c
        .descripcion
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(600)
        .collect();
    c.licencia = c.licencia.map(|s| s.chars().take(100).collect());
    c
}
/// Catálogo comunitario abierto: solo metadatos declarativos; no código, descargas ni comandos.
#[derive(Deserialize)]
struct Catalogo {
    version: u32,
    entradas: Vec<Publicacion>,
}
#[derive(Deserialize)]
struct Publicacion {
    nombre: String,
    url: String,
    #[serde(default)]
    descripcion: String,
    #[serde(default)]
    licencia: Option<String>,
    categorias: Vec<String>,
}

pub fn importar_catalogo(json: &str) -> Result<Vec<(Candidato, Vec<String>)>, String> {
    if json.len() > 2 * 1024 * 1024 {
        return Err("Catálogo superior a 2 MiB".into());
    }
    let c: Catalogo = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if c.version != 1 {
        return Err("Versión de catálogo no compatible".into());
    }
    if c.entradas.len() > 1000 {
        return Err("Máximo 1000 publicaciones por catálogo".into());
    }
    let mut salida = Vec::new();
    for p in c.entradas {
        let Some(id) = origen::identidad_enlace(&p.url) else {
            return Err(format!("URL no válida: {}", p.nombre));
        };
        if p.nombre.trim().is_empty() {
            return Err("Publicación sin nombre".into());
        }
        let mut categorias: Vec<_> = p
            .categorias
            .into_iter()
            .filter(|s| crate::explorador::CATEGORIAS.iter().any(|(k, _, _)| k == s))
            .collect();
        categorias.sort();
        categorias.dedup();
        if categorias.is_empty() {
            categorias.push("otros".into());
        }
        salida.push((
            acotar(Candidato {
                id,
                nombre_completo: p.nombre,
                url: p.url,
                descripcion: p.descripcion,
                estrellas: 0,
                licencia: p.licencia,
            }),
            categorias,
        ));
    }
    Ok(salida)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gitlab_normaliza_y_excluye_enlaces_ajenos() {
        let r=Fuente::GitLab.parsear(r#"[{"path_with_namespace":"x/grupo/tema","web_url":"https://gitlab.com/x/grupo/tema","star_count":8},{"path_with_namespace":"x/y","web_url":"https://example.com/x/y"}]"#).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].estrellas, 8);
        assert_eq!(r[0].licencia, None);
    }
    #[test]
    fn codeberg_no_privados() {
        let r=Fuente::Codeberg.parsear(r#"{"data":[{"full_name":"a/b","html_url":"https://codeberg.org/a/b","stars_count":2},{"full_name":"a/c","html_url":"https://codeberg.org/a/c","private":true}]}"#).unwrap();
        assert_eq!(r.len(), 1);
    }
    #[test]
    fn aur_metadatos_no_git() {
        let r = Fuente::Aur
            .parsear(r#"{"results":[{"Name":"foo-theme","Description":"tema","NumVotes":9}]}"#)
            .unwrap();
        assert_eq!(r[0].estrellas, 9);
        assert!(origen::repositorio(&r[0].url).is_err());
    }
    #[test]
    fn catalogo_importable() {
        let c=importar_catalogo(r#"{"version":1,"entradas":[{"nombre":"Mascota","url":"https://example.org/pet","categorias":["mascotas","inventada"]}]}"#).unwrap();
        assert_eq!(c[0].1, vec!["mascotas"]);
        assert!(origen::repositorio(&c[0].0.url).is_err());
        assert!(importar_catalogo(
            r#"{"version":1,"entradas":[{"nombre":"X","url":"file:///tmp/x","categorias":[]}]}"#
        )
        .is_err());
    }
}
