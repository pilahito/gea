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
    Gnome,
    Kde,
    Pling,
    Flathub,
    Lemmy,
}
pub const FUENTES: &[Fuente] = &[
    Fuente::GitHub,
    Fuente::GitLab,
    Fuente::Codeberg,
    Fuente::Aur,
    Fuente::Gnome,
    Fuente::Kde,
    Fuente::Pling,
    Fuente::Flathub,
    Fuente::Lemmy,
];
#[derive(Debug, Clone)]
pub struct Peticion {
    pub url: String,
    pub json: Option<String>,
}

impl Fuente {
    pub fn id(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
            Self::Codeberg => "codeberg",
            Self::Aur => "aur",
            Self::Gnome => "gnome",
            Self::Kde => "kde-store",
            Self::Pling => "pling",
            Self::Flathub => "flathub",
            Self::Lemmy => "lemmy",
        }
    }
    pub fn nombre(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
            Self::Codeberg => "Codeberg",
            Self::Aur => "AUR",
            Self::Gnome => "GNOME Extensions",
            Self::Kde => "KDE Store",
            Self::Pling => "Pling",
            Self::Flathub => "Flathub",
            Self::Lemmy => "Lemmy",
        }
    }
    pub fn host(self) -> &'static str {
        match self {
            Self::GitHub => "github.com",
            Self::GitLab => "gitlab.com",
            Self::Codeberg => "codeberg.org",
            Self::Aur => "aur.archlinux.org",
            Self::Gnome => "extensions.gnome.org",
            Self::Kde => "store.kde.org",
            Self::Pling => "www.pling.com",
            Self::Flathub => "flathub.org",
            Self::Lemmy => "lemmy.world",
        }
    }
    pub fn acepta(self, clave: &str) -> bool {
        match self {
            Self::Lemmy => clave == "inspiracion",
            Self::Gnome => matches!(
                clave,
                "gnome"
                    | "extensiones"
                    | "widgets"
                    | "docks"
                    | "barras"
                    | "temas"
                    | "bloqueo"
                    | "notificaciones"
                    | "calendarios"
                    | "productividad"
                    | "accesibilidad"
                    | "efectos"
                    | "ia"
                    | "mascotas"
            ),
            Self::Flathub => matches!(
                clave,
                "mascotas"
                    | "ia"
                    | "fondos"
                    | "animaciones"
                    | "audio"
                    | "terminal"
                    | "lanzadores"
                    | "gestores"
                    | "dolphin"
                    | "thunar"
                    | "nautilus"
                    | "nemo"
                    | "konsole"
                    | "kitty"
                    | "ghostty"
                    | "productividad"
                    | "accesibilidad"
                    | "calendarios"
                    | "otros"
            ),
            _ => clave != "inspiracion",
        }
    }
    pub fn paginada(self) -> bool {
        !matches!(self, Self::Aur | Self::Flathub | Self::Lemmy)
    }
    pub fn indicador(self) -> &'static str {
        match self {
            Self::GitHub | Self::GitLab | Self::Codeberg => "Estrellas",
            Self::Aur | Self::Lemmy => "Votos",
            Self::Gnome | Self::Kde | Self::Pling => "Descargas",
            Self::Flathub => "Instalaciones/mes",
        }
    }
    pub fn peticion(self, consulta: &str, clave: &str, pagina: u32) -> Peticion {
        let termino = if self == Self::GitHub {
            consulta
        } else if matches!(self, Self::Gnome | Self::Kde | Self::Pling | Self::Flathub) {
            palabra_tienda(clave)
        } else {
            palabra(clave)
        };
        self.peticion_texto(termino, pagina)
    }
    pub fn peticion_texto(self, termino: &str, pagina: u32) -> Peticion {
        let q = codificar(termino);
        let mut json = None;
        let url=match self {
            Self::GitHub=>format!("https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=24&page={pagina}"),
            Self::GitLab=>format!("https://gitlab.com/api/v4/projects?search={q}&visibility=public&archived=false&simple=true&order_by=star_count&sort=desc&per_page=24&page={pagina}"),
            Self::Codeberg=>format!("https://codeberg.org/api/v1/repos/search?q={q}&includeDesc=true&archived=false&limit=24&page={pagina}"),
            Self::Aur=>format!("https://aur.archlinux.org/rpc/v5/search/{q}?by=name-desc"),
            Self::Gnome=>format!("https://extensions.gnome.org/api/v1/extensions/search/{q}/?page={pagina}"),
            Self::Kde=>format!("https://api.kde-look.org/ocs/v1/content/data?search={q}&pagesize=10&page={}&sortmode=new",pagina.saturating_sub(1)),
            Self::Pling=>format!("https://api.pling.com/ocs/v1/content/data?search={q}&pagesize=10&page={}&sortmode=new",pagina.saturating_sub(1)),
            Self::Flathub=>{
                json=Some(serde_json::json!({"query":termino,"filters":[]}).to_string());
                "https://flathub.org/api/v2/search".into()
            },
            Self::Lemmy=>"https://lemmy.world/api/v3/post/list?community_name=unixporn%40lemmy.ml&sort=New&limit=24".into(),
        };
        Peticion { url, json }
    }
    pub fn parsear(self, json: &str) -> Result<Vec<Candidato>, String> {
        if self == Self::GitHub {
            return Ok(descubrir::parsear_busqueda(json)?
                .into_iter()
                .filter(|c| origen::repositorio(&c.url).is_ok_and(|r| r.host == self.host()))
                .map(acotar)
                .collect());
        }
        if matches!(self, Self::Kde | Self::Pling) {
            return parsear_ocs(self, json);
        }
        if matches!(self, Self::Gnome | Self::Flathub | Self::Lemmy) {
            return parsear_tienda(self, json);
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
                preview_url: None,
            }));
        }
        salida.sort_by_key(|c| std::cmp::Reverse(c.estrellas));
        salida.truncate(24);
        Ok(salida)
    }
}
pub fn fuente_url(url: &str) -> Option<Fuente> {
    let h = origen::host_https(url)?;
    FUENTES.iter().copied().find(|f| f.host() == h)
}
pub fn appid_valido(s: &str) -> bool {
    let p: Vec<_> = s.split('.').collect();
    p.len() >= 3
        && s.len() <= 255
        && p.iter().all(|c| {
            !c.is_empty()
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
}
fn preview_https(raw: &str) -> Option<String> {
    let u = raw.trim();
    if u.starts_with("https://") && !u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        Some(u.to_string())
    } else {
        None
    }
}
fn candidato(
    f: Fuente,
    n: &str,
    url: String,
    desc: &str,
    metric: u64,
    lic: Option<String>,
    preview_url: Option<String>,
) -> Candidato {
    acotar(Candidato {
        id: format!("{}:{}", f.id(), url),
        nombre_completo: n.into(),
        url,
        descripcion: desc.into(),
        estrellas: metric,
        licencia: lic,
        preview_url: preview_url.and_then(|u| preview_https(&u)),
    })
}
fn parsear_tienda(f: Fuente, json: &str) -> Result<Vec<Candidato>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let campo = match f {
        Fuente::Gnome => "results",
        Fuente::Flathub => "hits",
        Fuente::Lemmy => "posts",
        _ => return Err("Proveedor inválido".into()),
    };
    let arr = v[campo]
        .as_array()
        .ok_or("Respuesta de tienda no reconocida")?;
    let mut r = vec![];
    for item in arr.iter().take(24) {
        let entrada = match f {
            Fuente::Gnome => {
                let (Some(n), Some(id), Some(link)) = (
                    item["name"].as_str(),
                    item["id"].as_u64(),
                    item["link"].as_str(),
                ) else {
                    continue;
                };
                if !link.starts_with(&format!("/extension/{id}/")) {
                    continue;
                }
                let u = format!("https://extensions.gnome.org{link}");
                let preview = item["screenshot"]
                    .as_str()
                    .or_else(|| item["icon"].as_str())
                    .map(|p| {
                        if p.starts_with('/') {
                            format!("https://extensions.gnome.org{p}")
                        } else {
                            p.to_string()
                        }
                    });
                candidato(
                    f,
                    n,
                    u,
                    item["description"].as_str().unwrap_or(""),
                    item["downloads"].as_u64().unwrap_or(0),
                    None,
                    preview,
                )
            }
            Fuente::Flathub => {
                let (Some(n), Some(id)) = (item["name"].as_str(), item["app_id"].as_str()) else {
                    continue;
                };
                if !appid_valido(id) || item["type"].as_str() != Some("desktop-application") {
                    continue;
                }
                let preview = item["icon"].as_str().map(String::from);
                candidato(
                    f,
                    n,
                    format!("https://flathub.org/apps/{id}"),
                    item["summary"].as_str().unwrap_or(""),
                    item["installs_last_month"].as_u64().unwrap_or(0),
                    item["project_license"].as_str().map(str::to_owned),
                    preview,
                )
            }
            Fuente::Lemmy => {
                let p = &item["post"];
                let c = &item["community"];
                if p["nsfw"].as_bool() != Some(false)
                    || c["nsfw"].as_bool() != Some(false)
                    || p["deleted"].as_bool() != Some(false)
                    || p["removed"].as_bool() != Some(false)
                    || c["name"].as_str() != Some("unixporn")
                {
                    continue;
                }
                let (Some(n), Some(id)) = (p["name"].as_str(), p["id"].as_u64()) else {
                    continue;
                };
                let preview = p["thumbnail_url"].as_str().map(String::from);
                candidato(
                    f,
                    n,
                    format!("https://lemmy.world/post/{id}"),
                    p["body"].as_str().unwrap_or(
                        "Inspiración de la comunidad; puede no incluir dotfiles descargables.",
                    ),
                    item["counts"]["upvotes"].as_u64().unwrap_or(0),
                    None,
                    preview,
                )
            }
            _ => unreachable!(),
        };
        if origen::host_https(&entrada.url) == Some(f.host()) {
            r.push(entrada)
        }
    }
    Ok(r)
}
fn parsear_ocs(f: Fuente, xml: &str) -> Result<Vec<Candidato>, String> {
    if xml.len() > 8 * 1024 * 1024 {
        return Err("Respuesta OCS demasiado grande".into());
    }
    // roxmltree no admite DTD por defecto. No hay entidades externas ni apertura de archivos.
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.tag_name().name() != "ocs" {
        return Err("Respuesta OCS no reconocida".into());
    }
    let meta = root
        .children()
        .find(|n| n.has_tag_name("meta"))
        .ok_or("OCS sin estado")?;
    let codigo = meta
        .children()
        .find(|n| n.has_tag_name("statuscode"))
        .and_then(|n| n.text())
        .unwrap_or("");
    if codigo != "100" {
        return Err(if codigo == "200" {
            "HTTP 429: límite OCS".into()
        } else {
            "OCS rechazó la consulta".into()
        });
    }
    let data = root
        .children()
        .find(|n| n.has_tag_name("data"))
        .ok_or("OCS sin datos")?;
    let mut r = vec![];
    for el in data
        .children()
        .filter(|n| n.has_tag_name("content"))
        .take(24)
    {
        let campo = |k: &str| {
            el.children()
                .find(|n| n.has_tag_name(k))
                .and_then(|n| n.text())
                .unwrap_or("")
        };
        let (id, nombre) = (campo("id"), campo("name"));
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || nombre.is_empty() {
            continue;
        }
        let descripcion = format!("{} · {}", campo("typename"), campo("summary"));
        // Se ignoran enlaces de descarga temporales, precios y tokens contenidos en OCS.
        let licencia = campo("licence");
        let preview = ["previewpic1", "smallpreviewpic1"]
            .into_iter()
            .map(campo)
            .find(|u| !u.trim().is_empty())
            .map(String::from);
        r.push(candidato(
            f,
            nombre,
            format!("https://{}/p/{id}", f.host()),
            &descripcion,
            campo("downloads").parse().unwrap_or(0),
            if licencia.trim().is_empty() {
                None
            } else {
                Some(licencia.to_owned())
            },
            preview,
        ));
    }
    Ok(r)
}
/// Las búsquedas de texto de algunas tiendas devuelven coincidencias muy amplias.
pub fn coincide_categoria(c: &Candidato, clave: &str) -> bool {
    let texto = format!("{} {}", c.nombre_completo, c.descripcion).to_lowercase();
    let tokens: Vec<&str> = texto.split(|ch: char| !ch.is_alphanumeric()).collect();
    let contiene = |palabras: &[&str]| palabras.iter().any(|p| texto.contains(p));
    let token = |palabras: &[&str]| palabras.iter().any(|p| tokens.contains(p));
    match clave {
        "dolphin" => {
            contiene(&["dolphin"])
                && !contiene(&[
                    "gamecube",
                    "wii emulator",
                    "dolphin emulator",
                    "dolphin-emu",
                ])
                && contiene(&[
                    "kde",
                    "file manager",
                    "service menu",
                    "servicemenu",
                    "context menu",
                    "org.kde.dolphin",
                    "dolphin menu",
                    "dolphin service",
                    "gestor de archivos",
                ])
        }
        "mascotas" => {
            token(&["pet", "pets", "mascot", "mascota", "mascotas"])
                || contiene(&[
                    "shimeji",
                    "bongocat",
                    "bongo cat",
                    "desktop companion",
                    "desktop buddy",
                    "live2d",
                    "desktop character",
                ])
        }
        "ia" => {
            token(&["gpt", "llm", "ai", "ia"])
                && contiene(&["chat", "assistant", "asistente", "language model"])
                || contiene(&[
                    "gemini",
                    "chatgpt",
                    "ollama",
                    "claude",
                    "artificial intelligence",
                    "inteligencia artificial",
                    "deepseek",
                    "openai",
                ])
        }
        _ => true,
    }
}
fn palabra_tienda(c: &str) -> &str {
    match c {
        "gnome" | "extensiones" => "extension",
        "kde" => "plasma",
        "temas" => "gtk theme",
        "widgets" => "widget",
        "docks" => "dock",
        "barras" => "panel",
        "bloqueo" => "lock screen",
        "inicio" => "sddm",
        "iconos" => "icon theme",
        "cursores" => "cursor",
        "fondos" => "wallpaper",
        "animaciones" => "animated wallpaper",
        "ia" => "AI chat",
        "mascotas" => "pet",
        "notificaciones" => "notification",
        "audio" => "audio visualizer",
        "lanzadores" => "launcher",
        "gestores" => "file manager",
        "productividad" => "productivity",
        "accesibilidad" => "accessibility",
        "calendarios" => "calendar",
        "fuentes" => "font",
        "efectos" => "window effect",
        "otros" => "desktop",
        _ => palabra(c),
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
    c.preview_url = c.preview_url.and_then(|u| preview_https(&u));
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
                preview_url: None,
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
    #[test]
    fn gnome_tienda_publica() {
        let r=Fuente::Gnome.parsear(r#"{"results":[{"id":17,"name":"Dock","link":"/extension/17/dock/","downloads":12},{"id":1,"name":"invalid","link":"https://evil.org/"}]}"#).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].url, "https://extensions.gnome.org/extension/17/dock/");
    }
    #[test]
    fn flathub_no_runtime_ni_id_invalido() {
        let p = Fuente::Flathub.peticion("wallpapers", "fondos", 1);
        assert!(p.json.unwrap().contains("wallpaper"));
        let r=Fuente::Flathub.parsear(r#"{"hits":[{"name":"Wallpaper","type":"desktop-application","app_id":"org.example.Wallpaper","project_license":"MIT","installs_last_month":12},{"name":"Runtime","type":"runtime","app_id":"org.example.Runtime"},{"name":"Invalid","type":"desktop-application","app_id":"../../etc/passwd"}]}"#).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].estrellas, 12);
    }
    #[test]
    fn ocs_solo_metadatos_y_rechaza_dtd() {
        let xml = r#"<ocs><meta><statuscode>100</statuscode></meta><data><content><id>123</id><name>Tema</name><typename>GTK</typename><summary>Test</summary><downloadlink1>https://evil.org/unsafe</downloadlink1></content></data></ocs>"#;
        for f in [Fuente::Kde, Fuente::Pling] {
            let r = f.parsear(xml).unwrap();
            assert_eq!(r[0].url, format!("https://{}/p/123", f.host()));
            assert_eq!(r[0].descripcion, "GTK · Test");
        }
        assert!(Fuente::Kde
            .parsear(r#"<!DOCTYPE ocs [<!ENTITY x SYSTEM "file:///etc/passwd">]><ocs>&x;</ocs>"#)
            .is_err());
    }
    #[test]
    fn lemmy_filtra_contenido_no_publico() {
        let r=Fuente::Lemmy.parsear(r#"{"posts":[{"post":{"id":1,"name":"Rice","nsfw":false,"deleted":false,"removed":false},"community":{"name":"unixporn","nsfw":false},"counts":{"upvotes":5}},{"post":{"id":2,"name":"NSFW","nsfw":true,"deleted":false,"removed":false},"community":{"name":"unixporn","nsfw":false}}]}"#).unwrap();
        assert_eq!(r.len(), 1);
    }
}
