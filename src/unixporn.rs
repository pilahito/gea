//! Escáner incremental educado de `r/unixporn` con historial local persistente.
//! - Consulta feeds públicos (`new.json` / `hot.json`) con fallback a `.rss` vía `roxmltree`.
//! - Respeta límites `429` y cabecera `Retry-After` con backoff exponencial.
//! - Persiste en `$XDG_DATA_HOME/gea/unixporn_history.json` con escritura atómica y rechazo de symlinks.
//! - Extrae etiquetas `[Hyprland]`, `[KDE]`, `[Niri]`, `[OC]`, etc., y repos GitHub/Codeberg/GitLab.

use crate::{origen, previews, rutas};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_HISTORIAL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BACKOFF_SEGS: u64 = 3600;
const BASE_BACKOFF_SEGS: u64 = 60;
const DEFAULT_INTERVALO_MIN: u64 = 30;
const DEFAULT_MAX_ENTRADAS: usize = 500;
const VERSION_ESQUEMA: u32 = 1;

static CONTADOR_TMP: AtomicU64 = AtomicU64::new(0);

/// `User-Agent` identificable de Gea para respetar las normas de Reddit.
pub fn user_agent() -> String {
    format!(
        "Gea/{} (Linux; +https://github.com/pilahito/gea)",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn ahora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn ruta_historial() -> PathBuf {
    rutas::ruta_unixporn_historial()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigUnixporn {
    #[serde(default = "si_por_defecto")]
    pub auto_escaneo: bool,
    #[serde(default = "intervalo_por_defecto")]
    pub intervalo_min: u64,
    #[serde(default = "max_por_defecto")]
    pub max_entradas: usize,
}

fn si_por_defecto() -> bool {
    true
}
fn intervalo_por_defecto() -> u64 {
    DEFAULT_INTERVALO_MIN
}
fn max_por_defecto() -> usize {
    DEFAULT_MAX_ENTRADAS
}

impl Default for ConfigUnixporn {
    fn default() -> Self {
        Self {
            auto_escaneo: true,
            intervalo_min: DEFAULT_INTERVALO_MIN,
            max_entradas: DEFAULT_MAX_ENTRADAS,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EstadoRateLimit {
    #[serde(default)]
    pub proximo_intento_unix: u64,
    #[serde(default)]
    pub fallos_consecutivos: u32,
    #[serde(default)]
    pub ultimo_aviso: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PostUnixporn {
    pub post_id: String,
    pub titulo: String,
    #[serde(default)]
    pub autor: String,
    pub permalink: String,
    #[serde(default)]
    pub imagen_url: Option<String>,
    #[serde(default)]
    pub texto: String,
    #[serde(default)]
    pub etiquetas: Vec<String>,
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub repo_principal: Option<String>,
    #[serde(default)]
    pub licencia_repo: Option<String>,
    #[serde(default)]
    pub votos: i64,
    #[serde(default)]
    pub fecha_publicacion: u64,
    #[serde(default)]
    pub fecha_detectado: u64,
    #[serde(default)]
    pub es_nuevo: bool,
    #[serde(default)]
    pub favorito: bool,
    #[serde(default)]
    pub comentarios_revisados: bool,
}

impl PostUnixporn {
    pub fn tiene_dotfiles(&self) -> bool {
        self.repo_principal.is_some() || !self.repos.is_empty()
    }

    pub fn coincide_entorno(&self, entorno: &str) -> bool {
        if entorno.is_empty() || entorno.eq_ignore_ascii_case("todos") {
            return true;
        }
        let needle = entorno.to_ascii_lowercase();
        self.etiquetas
            .iter()
            .any(|t| t.to_ascii_lowercase().contains(&needle))
            || self.titulo.to_ascii_lowercase().contains(&needle)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistorialUnixporn {
    #[serde(default = "version_esquema")]
    pub version: u32,
    #[serde(default)]
    pub ultimo_escaneo_unix: u64,
    #[serde(default)]
    pub config: ConfigUnixporn,
    #[serde(default)]
    pub rate_limit: EstadoRateLimit,
    #[serde(default)]
    pub entradas: Vec<PostUnixporn>,
}

fn version_esquema() -> u32 {
    VERSION_ESQUEMA
}

impl Default for HistorialUnixporn {
    fn default() -> Self {
        Self {
            version: VERSION_ESQUEMA,
            ultimo_escaneo_unix: 0,
            config: ConfigUnixporn::default(),
            rate_limit: EstadoRateLimit::default(),
            entradas: Vec::new(),
        }
    }
}

impl HistorialUnixporn {
    pub fn contar_nuevos(&self) -> usize {
        self.entradas.iter().filter(|e| e.es_nuevo).count()
    }
}

#[derive(Debug, Clone)]
pub struct ResumenEscaneo {
    pub nuevos: usize,
    pub actualizados: usize,
    pub fuente_usada: String,
    pub aviso: Option<String>,
    pub total_historial: usize,
}

/// Extrae etiquetas entre corchetes del título (`[Hyprland]`, `[KDE]`, `[Niri]`, `[OC]`, etc.).
pub fn extraer_etiquetas(titulo: &str) -> Vec<String> {
    let mut vistas = BTreeSet::new();
    let mut out = Vec::new();
    let mut resto = titulo;
    while let Some(inicio) = resto.find('[') {
        let despues = &resto[inicio + 1..];
        let Some(fin) = despues.find(']') else {
            break;
        };
        let cruda = despues[..fin].trim();
        if !cruda.is_empty() && cruda.len() <= 32 {
            // Normalizar ligeras variantes habituales
            let low = cruda.to_ascii_lowercase();
            let norm = match low.as_str() {
                "hypr" | "hyprland" => "Hyprland".to_string(),
                "kde" | "plasma" | "kde plasma" => "KDE".to_string(),
                "niri" => "Niri".to_string(),
                "gnome" => "GNOME".to_string(),
                "sway" => "Sway".to_string(),
                "i3" | "i3wm" => "i3".to_string(),
                "oc" => "OC".to_string(),
                "workflow" => "Workflow".to_string(),
                "screenshot" => "Screenshot".to_string(),
                _ => cruda.to_string(),
            };
            if vistas.insert(norm.to_ascii_lowercase()) {
                out.push(norm);
            }
        }
        resto = &despues[fin + 1..];
    }
    out
}

/// Extrae enlaces válidos a repositorios GitHub, GitLab o Codeberg de un texto o HTML,
/// ignorando imágenes, avatars, shields y dominios externos.
pub fn extraer_repos(texto: &str) -> Vec<String> {
    let mut vistas = BTreeSet::new();
    let mut out = Vec::new();
    for raw in texto.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';'
            )
    }) {
        let limpia = raw.trim_end_matches(['.', ':', '!', '?', '\\']);
        if !limpia.starts_with("https://") {
            continue;
        }
        let lower = limpia.to_ascii_lowercase();
        // Ignorar imágenes directas y recursos no-repo
        let sin_q = lower.split(['?', '#']).next().unwrap_or(&lower);
        if sin_q.ends_with(".png")
            || sin_q.ends_with(".jpg")
            || sin_q.ends_with(".jpeg")
            || sin_q.ends_with(".webp")
            || sin_q.ends_with(".gif")
            || sin_q.ends_with(".svg")
            || lower.contains("user-attachments/assets")
            || lower.contains("raw.githubusercontent.com")
        {
            continue;
        }
        // Recortar subrutas comunes como /tree/main/... o /blob/... para normalizar al repo
        let base_opt = normalizar_url_repo(limpia);
        if let Some(base) = base_opt {
            if let Ok(repo) = origen::repositorio(&base) {
                let canon = repo.url();
                if vistas.insert(canon.to_ascii_lowercase()) {
                    out.push(canon);
                }
            }
        }
    }
    out
}

fn normalizar_url_repo(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let mut parts = rest.split('/').filter(|s| !s.is_empty());
    let host = parts.next()?.to_ascii_lowercase();
    if !matches!(host.as_str(), "github.com" | "gitlab.com" | "codeberg.org") {
        return None;
    }
    let owner = parts.next()?;
    let repo_raw = parts.next()?;
    let repo = repo_raw
        .split(['?', '#'])
        .next()
        .unwrap_or(repo_raw)
        .trim_end_matches(".git");
    if owner.eq_ignore_ascii_case("topics")
        || owner.eq_ignore_ascii_case("explore")
        || owner.eq_ignore_ascii_case("settings")
        || owner.eq_ignore_ascii_case("search")
        || owner.eq_ignore_ascii_case("sponsors")
        || repo.is_empty()
        || repo.contains("..")
    {
        return None;
    }
    Some(format!("https://{host}/{owner}/{repo}"))
}

fn decodificar_html_min(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
}

fn url_imagen_segura(u: &str) -> Option<String> {
    let dec = decodificar_html_min(u.trim());
    if !dec.starts_with("https://") {
        return None;
    }
    let low = dec.to_ascii_lowercase();
    let sin_q = low.split(['?', '#']).next().unwrap_or(&low);
    if sin_q.ends_with(".png")
        || sin_q.ends_with(".jpg")
        || sin_q.ends_with(".jpeg")
        || sin_q.ends_with(".webp")
        || sin_q.ends_with(".gif")
        || low.contains("preview.redd.it/")
        || low.contains("i.redd.it/")
    {
        Some(dec)
    } else {
        None
    }
}

fn validar_post_id(id: &str) -> Option<String> {
    let clean = id.trim().trim_start_matches("t3_");
    if clean.is_empty() || clean.len() > 32 {
        return None;
    }
    if clean
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        Some(clean.to_string())
    } else {
        None
    }
}

/// Parsea el JSON público de Reddit (`new.json` / `hot.json`).
pub fn parsear_feed_json(contenido: &str, ahora: u64) -> Result<Vec<PostUnixporn>, String> {
    let v: Value =
        serde_json::from_str(contenido).map_err(|e| format!("JSON inválido de Reddit: {e}"))?;
    let children = v
        .pointer("/data/children")
        .and_then(Value::as_array)
        .ok_or_else(|| "Estructura de feed Reddit inesperada".to_string())?;
    let mut out = Vec::new();
    for ch in children {
        let Some(d) = ch.get("data") else {
            continue;
        };
        if d.get("stickied").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let Some(post_id) = d
            .get("id")
            .and_then(Value::as_str)
            .and_then(validar_post_id)
        else {
            continue;
        };
        let titulo = d
            .get("title")
            .and_then(Value::as_str)
            .map(decodificar_html_min)
            .unwrap_or_default();
        if titulo.trim().is_empty() {
            continue;
        }
        let autor = d
            .get("author")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let perm_raw = d.get("permalink").and_then(Value::as_str).unwrap_or("");
        let permalink = if perm_raw.starts_with('/') {
            format!("https://www.reddit.com{perm_raw}")
        } else if perm_raw.starts_with("https://") {
            perm_raw.to_string()
        } else {
            format!("https://www.reddit.com/r/unixporn/comments/{post_id}/")
        };
        let texto = d
            .get("selftext")
            .and_then(Value::as_str)
            .map(decodificar_html_min)
            .unwrap_or_default();
        let url_post = d.get("url").and_then(Value::as_str).unwrap_or("");
        let imagen_url = url_imagen_segura(url_post).or_else(|| {
            d.pointer("/preview/images/0/source/url")
                .and_then(Value::as_str)
                .and_then(url_imagen_segura)
        });
        let votos = d.get("ups").and_then(Value::as_i64).unwrap_or(0);
        let fecha_publicacion = d
            .get("created_utc")
            .and_then(Value::as_f64)
            .map(|f| f.max(0.0) as u64)
            .unwrap_or(ahora);
        let etiquetas = extraer_etiquetas(&titulo);
        let mut repos = extraer_repos(&texto);
        if repos.is_empty() {
            repos = extraer_repos(url_post);
        }
        let repo_principal = repos.first().cloned();
        out.push(PostUnixporn {
            post_id,
            titulo,
            autor,
            permalink,
            imagen_url,
            texto,
            etiquetas,
            repos,
            repo_principal,
            licencia_repo: None,
            votos,
            fecha_publicacion,
            fecha_detectado: ahora,
            es_nuevo: true,
            favorito: false,
            comentarios_revisados: false,
        });
    }
    Ok(out)
}

/// Parsea el feed Atom/RSS de respaldo (`new.rss` / `hot.rss`).
pub fn parsear_feed_rss(xml: &str, ahora: u64) -> Result<Vec<PostUnixporn>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("XML RSS inválido: {e}"))?;
    let mut out = Vec::new();
    for node in doc
        .descendants()
        .filter(|n| n.has_tag_name("entry") || n.has_tag_name("item"))
    {
        let hijo = |nombre: &str| {
            node.children()
                .find(|c| c.has_tag_name(nombre))
                .and_then(|c| c.text())
        };
        let raw_id = hijo("id").or_else(|| hijo("guid")).unwrap_or("");
        let post_id_opt = raw_id
            .rsplit('/')
            .find(|s| !s.is_empty())
            .and_then(validar_post_id)
            .or_else(|| validar_post_id(raw_id));
        let Some(post_id) = post_id_opt else {
            continue;
        };
        let titulo = hijo("title").map(decodificar_html_min).unwrap_or_default();
        if titulo.trim().is_empty() {
            continue;
        }
        let permalink = node
            .children()
            .find(|c| c.has_tag_name("link"))
            .and_then(|c| c.attribute("href").or_else(|| c.text()))
            .filter(|s| s.starts_with("https://"))
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("https://www.reddit.com/r/unixporn/comments/{post_id}/"));
        let autor = node
            .children()
            .find(|c| c.has_tag_name("author"))
            .and_then(|a| a.children().find(|c| c.has_tag_name("name")))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim_start_matches("/u/")
            .to_string();
        let contenido_html = hijo("content")
            .or_else(|| hijo("description"))
            .map(decodificar_html_min)
            .unwrap_or_default();
        let imagen_url = extraer_primera_img_html(&contenido_html);
        let repos = extraer_repos(&contenido_html);
        let repo_principal = repos.first().cloned();
        let etiquetas = extraer_etiquetas(&titulo);
        out.push(PostUnixporn {
            post_id,
            titulo,
            autor,
            permalink,
            imagen_url,
            texto: String::new(),
            etiquetas,
            repos,
            repo_principal,
            licencia_repo: None,
            votos: 0,
            fecha_publicacion: ahora,
            fecha_detectado: ahora,
            es_nuevo: true,
            favorito: false,
            comentarios_revisados: false,
        });
    }
    Ok(out)
}

fn extraer_primera_img_html(html: &str) -> Option<String> {
    let mut resto = html;
    while let Some(i) = resto.find("<img") {
        let sub = &resto[i..];
        let Some(fin) = sub.find('>') else {
            break;
        };
        let tag = &sub[..fin];
        if let Some(si) = tag.find("src=\"") {
            let val = &tag[si + 5..];
            if let Some(sf) = val.find('"') {
                if let Some(u) = url_imagen_segura(&val[..sf]) {
                    return Some(u);
                }
            }
        }
        resto = &sub[fin + 1..];
    }
    None
}

/// Fusiona entradas recién escaneadas con el historial deduplicando por `post_id`.
/// Devuelve `(nuevos, actualizados)`. Conserva siempre los favoritos al recortar al máximo.
pub fn fusionar_entradas(
    hist: &mut HistorialUnixporn,
    entradas: Vec<PostUnixporn>,
) -> (usize, usize) {
    let mut indice: HashMap<String, usize> = hist
        .entradas
        .iter()
        .enumerate()
        .map(|(i, e)| (e.post_id.clone(), i))
        .collect();
    let mut nuevos = 0usize;
    let mut actualizados = 0usize;

    for mut post in entradas {
        if let Some(&idx) = indice.get(&post.post_id) {
            let existente = &mut hist.entradas[idx];
            if post.votos > 0 {
                existente.votos = post.votos;
            }
            if existente.imagen_url.is_none() {
                existente.imagen_url = post.imagen_url;
            }
            for r in post.repos {
                if !existente.repos.iter().any(|e| e.eq_ignore_ascii_case(&r)) {
                    existente.repos.push(r);
                }
            }
            if existente.repo_principal.is_none() {
                existente.repo_principal = existente.repos.first().cloned();
            }
            actualizados += 1;
        } else {
            post.es_nuevo = true;
            let idx = hist.entradas.len();
            indice.insert(post.post_id.clone(), idx);
            hist.entradas.push(post);
            nuevos += 1;
        }
    }

    // Ordenar más recientes primero (fecha_publicacion, luego fecha_detectado)
    hist.entradas
        .sort_by_key(|e| std::cmp::Reverse((e.fecha_publicacion, e.fecha_detectado)));
    recortar_conservando_favoritos(hist);
    (nuevos, actualizados)
}

fn recortar_conservando_favoritos(hist: &mut HistorialUnixporn) {
    let max = hist.config.max_entradas.max(1);
    if hist.entradas.len() <= max {
        return;
    }
    let mut no_fav_permitidos =
        max.saturating_sub(hist.entradas.iter().filter(|e| e.favorito).count());
    let mut conservadas = Vec::with_capacity(hist.entradas.len().min(max));
    for e in hist.entradas.drain(..) {
        if e.favorito {
            conservadas.push(e);
        } else if no_fav_permitidos > 0 {
            no_fav_permitidos -= 1;
            conservadas.push(e);
        }
    }
    hist.entradas = conservadas;
}

pub fn marcar_favorito(hist: &mut HistorialUnixporn, post_id: &str, fav: bool) -> bool {
    if let Some(e) = hist.entradas.iter_mut().find(|e| e.post_id == post_id) {
        e.favorito = fav;
        true
    } else {
        false
    }
}

pub fn marcar_todo_leido(hist: &mut HistorialUnixporn) -> usize {
    let mut n = 0usize;
    for e in &mut hist.entradas {
        if e.es_nuevo {
            e.es_nuevo = false;
            n += 1;
        }
    }
    n
}

pub fn limpiar_no_favoritos(hist: &mut HistorialUnixporn) -> usize {
    let antes = hist.entradas.len();
    hist.entradas.retain(|e| e.favorito);
    antes.saturating_sub(hist.entradas.len())
}

/// Calcula el backoff ante HTTP `429` respetando `Retry-After` (segundos) o aplicando
/// backoff exponencial acotado (`60s * 2^fallos`, máx. 1 hora).
pub fn calcular_backoff_429(
    retry_after: Option<&str>,
    fallos_consecutivos: u32,
    ahora: u64,
) -> (u64, u64) {
    let espera_header = retry_after
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&v| v > 0);
    let exp = fallos_consecutivos.min(6);
    let espera_exp = BASE_BACKOFF_SEGS.saturating_mul(1u64 << exp);
    let espera = espera_header
        .unwrap_or(espera_exp)
        .clamp(15, MAX_BACKOFF_SEGS);
    (espera, ahora.saturating_add(espera))
}

/// Indica si procede lanzar un escaneo automático en segundo plano.
pub fn debe_escanear(hist: &HistorialUnixporn, ahora: u64) -> bool {
    if !hist.config.auto_escaneo {
        return false;
    }
    if ahora < hist.rate_limit.proximo_intento_unix {
        return false;
    }
    let intervalo = hist.config.intervalo_min.max(5).saturating_mul(60);
    ahora.saturating_sub(hist.ultimo_escaneo_unix) >= intervalo
}

fn validar_no_symlink(ruta: &Path) -> Result<(), String> {
    match fs::symlink_metadata(ruta) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Se rechaza enlace simbólico por seguridad: {}",
                    ruta.display()
                ));
            }
            if !meta.file_type().is_file() {
                return Err(format!(
                    "La ruta no es un archivo regular: {}",
                    ruta.display()
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("No se pudo inspeccionar {}: {e}", ruta.display())),
    }
}

/// Carga el historial validando que no sea un symlink y respetando un límite de tamaño seguro.
pub fn cargar(ruta: &Path) -> Result<HistorialUnixporn, String> {
    validar_no_symlink(ruta)?;
    if !ruta.exists() {
        return Ok(HistorialUnixporn::default());
    }
    let meta = fs::metadata(ruta).map_err(|e| format!("Error leyendo metadatos: {e}"))?;
    if meta.len() > MAX_HISTORIAL_BYTES {
        return Err("El historial de r/unixporn supera el límite seguro de 16 MB.".into());
    }
    let txt =
        fs::read_to_string(ruta).map_err(|e| format!("No se pudo leer {}: {e}", ruta.display()))?;
    serde_json::from_str(&txt).map_err(|e| format!("Historial de r/unixporn corrupto: {e}"))
}

/// Guarda el historial de forma atómica (`.tmp` + `rename`) rechazando symlinks.
pub fn guardar(ruta: &Path, hist: &HistorialUnixporn) -> Result<(), String> {
    validar_no_symlink(ruta)?;
    let padre = ruta
        .parent()
        .ok_or_else(|| "Ruta de historial sin directorio padre".to_string())?;
    fs::create_dir_all(padre).map_err(|e| format!("No se pudo crear {}: {e}", padre.display()))?;
    if fs::symlink_metadata(padre)
        .map_err(|e| format!("No se pudo verificar {}: {e}", padre.display()))?
        .file_type()
        .is_symlink()
    {
        return Err("El directorio del historial no puede ser un enlace simbólico.".into());
    }
    let n = CONTADOR_TMP.fetch_add(1, Ordering::Relaxed);
    let nombre = ruta
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unixporn_history.json");
    let tmp = padre.join(format!(".{nombre}.{}.{n}.tmp", std::process::id()));
    let datos = serde_json::to_vec_pretty(hist)
        .map_err(|e| format!("No se pudo serializar el historial: {e}"))?;
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| format!("No se pudo crear archivo temporal: {e}"))?;
    if let Err(e) = f.write_all(&datos).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("No se pudo escribir el historial: {e}"));
    }
    drop(f);
    fs::rename(&tmp, ruta).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("No se pudo actualizar {}: {e}", ruta.display())
    })
}

struct RespuestaHttp {
    codigo: u16,
    retry_after: Option<String>,
    cuerpo: String,
}

fn extraer_retry_after(headers: &str) -> Option<String> {
    for linea in headers.lines() {
        let low = linea.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("retry-after:") {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn peticion_http(url: &str) -> Result<RespuestaHttp, String> {
    let n = CONTADOR_TMP.fetch_add(1, Ordering::Relaxed);
    let hdr = std::env::temp_dir().join(format!("gea-up-hdr-{}-{n}.txt", std::process::id()));
    let out = Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "15",
            "--max-filesize",
            "4194304",
            "-A",
            &user_agent(),
            "-D",
            &hdr.to_string_lossy(),
            "-w",
            "\n%{http_code}",
            url,
        ])
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl: {e}"))?;
    let headers = fs::read_to_string(&hdr).unwrap_or_default();
    let _ = fs::remove_file(&hdr);
    if !out.status.success() {
        return Err(format!("Error de red (curl {})", out.status));
    }
    let todo = String::from_utf8_lossy(&out.stdout).to_string();
    let (cuerpo, codigo_str) = todo.rsplit_once('\n').unwrap_or(("", todo.as_str()));
    let codigo = codigo_str.trim().parse::<u16>().unwrap_or(0);
    Ok(RespuestaHttp {
        codigo,
        retry_after: extraer_retry_after(&headers),
        cuerpo: cuerpo.to_string(),
    })
}

/// Ejecuta un escaneo incremental de `r/unixporn` (`new` o `hot`), respetando `429`/`Retry-After`,
/// con fallback automático a `.rss`, y guarda el resultado de forma atómica.
pub fn escanear_y_guardar(ruta: &Path, feed: &str) -> Result<ResumenEscaneo, String> {
    let mut hist = cargar(ruta).unwrap_or_default();
    let ahora = ahora_unix();
    if ahora < hist.rate_limit.proximo_intento_unix {
        let falta = hist.rate_limit.proximo_intento_unix.saturating_sub(ahora);
        return Err(format!(
            "En enfriamiento por límite de Reddit. Próximo intento en {falta} s."
        ));
    }
    let feed_limpio = if feed.eq_ignore_ascii_case("hot") {
        "hot"
    } else {
        "new"
    };
    let url_json =
        format!("https://www.reddit.com/r/unixporn/{feed_limpio}.json?limit=35&raw_json=1");
    let url_rss = format!("https://www.reddit.com/r/unixporn/{feed_limpio}.rss");

    let (entradas, fuente_usada, mut aviso) = match peticion_http(&url_json) {
        Ok(resp) if resp.codigo == 200 => match parsear_feed_json(&resp.cuerpo, ahora) {
            Ok(lista) => (lista, format!("r/unixporn/{feed_limpio}.json"), None),
            Err(e) => match peticion_http(&url_rss) {
                Ok(r2) if r2.codigo == 200 => {
                    let lista = parsear_feed_rss(&r2.cuerpo, ahora)?;
                    (
                        lista,
                        format!("r/unixporn/{feed_limpio}.rss"),
                        Some(format!("JSON no disponible ({e}); usando RSS.")),
                    )
                }
                _ => return Err(e),
            },
        },
        Ok(resp) if resp.codigo == 429 => {
            let (espera, hasta) = calcular_backoff_429(
                resp.retry_after.as_deref(),
                hist.rate_limit.fallos_consecutivos,
                ahora,
            );
            hist.rate_limit.fallos_consecutivos =
                hist.rate_limit.fallos_consecutivos.saturating_add(1);
            hist.rate_limit.proximo_intento_unix = hasta;
            let msg = format!("Reddit devolvió HTTP 429. Pausa automática de {espera} s.");
            hist.rate_limit.ultimo_aviso = Some(msg.clone());
            let _ = guardar(ruta, &hist);
            return Err(msg);
        }
        Ok(resp) => {
            let fallback_err = format!("Reddit JSON devolvió HTTP {}", resp.codigo);
            match peticion_http(&url_rss) {
                Ok(r2) if r2.codigo == 200 => {
                    let lista = parsear_feed_rss(&r2.cuerpo, ahora)?;
                    (
                        lista,
                        format!("r/unixporn/{feed_limpio}.rss"),
                        Some(format!("{fallback_err}; usando RSS de respaldo.")),
                    )
                }
                Ok(r2) if r2.codigo == 429 => {
                    let (espera, hasta) = calcular_backoff_429(
                        r2.retry_after.as_deref(),
                        hist.rate_limit.fallos_consecutivos,
                        ahora,
                    );
                    hist.rate_limit.fallos_consecutivos =
                        hist.rate_limit.fallos_consecutivos.saturating_add(1);
                    hist.rate_limit.proximo_intento_unix = hasta;
                    let msg = format!("Reddit RSS devolvió HTTP 429. Pausa de {espera} s.");
                    hist.rate_limit.ultimo_aviso = Some(msg.clone());
                    let _ = guardar(ruta, &hist);
                    return Err(msg);
                }
                _ => return Err(fallback_err),
            }
        }
        Err(e) => return Err(e),
    };

    hist.rate_limit.fallos_consecutivos = 0;
    hist.rate_limit.proximo_intento_unix = 0;
    hist.rate_limit.ultimo_aviso = aviso.clone();
    hist.ultimo_escaneo_unix = ahora;

    let (nuevos, actualizados) = fusionar_entradas(&mut hist, entradas);
    if nuevos == 0 && actualizados == 0 && aviso.is_none() {
        aviso = Some("Sin publicaciones nuevas en esta comprobación.".into());
    }
    guardar(ruta, &hist)?;
    Ok(ResumenEscaneo {
        nuevos,
        actualizados,
        fuente_usada,
        aviso,
        total_historial: hist.entradas.len(),
    })
}

/// Consulta bajo demanda los comentarios de un post para detectar repos de dotfiles del autor (`OP`).
pub fn buscar_repo_en_comentarios(ruta: &Path, post_id: &str) -> Result<Option<String>, String> {
    let id = validar_post_id(post_id).ok_or_else(|| "ID de post inválido".to_string())?;
    let mut hist = cargar(ruta)?;
    let ahora = ahora_unix();
    if ahora < hist.rate_limit.proximo_intento_unix {
        let falta = hist.rate_limit.proximo_intento_unix.saturating_sub(ahora);
        return Err(format!(
            "Espera {falta} s antes de volver a consultar Reddit."
        ));
    }
    let autor = hist
        .entradas
        .iter()
        .find(|e| e.post_id == id)
        .map(|e| e.autor.clone())
        .unwrap_or_default();
    let url = format!("https://www.reddit.com/r/unixporn/comments/{id}.json?limit=25&raw_json=1");
    let resp = peticion_http(&url)?;
    if resp.codigo == 429 {
        let (espera, hasta) = calcular_backoff_429(
            resp.retry_after.as_deref(),
            hist.rate_limit.fallos_consecutivos,
            ahora,
        );
        hist.rate_limit.fallos_consecutivos = hist.rate_limit.fallos_consecutivos.saturating_add(1);
        hist.rate_limit.proximo_intento_unix = hasta;
        let _ = guardar(ruta, &hist);
        return Err(format!("HTTP 429. Pausa automática de {espera} s."));
    }
    if resp.codigo != 200 {
        return Err(format!(
            "No se pudieron leer comentarios (HTTP {}).",
            resp.codigo
        ));
    }
    let v: Value = serde_json::from_str(&resp.cuerpo)
        .map_err(|e| format!("Respuesta inválida al leer comentarios: {e}"))?;
    let mut encontrados = Vec::new();
    if let Some(comments) = v
        .as_array()
        .and_then(|arr| arr.get(1))
        .and_then(|c| c.pointer("/data/children"))
        .and_then(Value::as_array)
    {
        for ch in comments {
            let Some(d) = ch.get("data") else { continue };
            let c_autor = d.get("author").and_then(Value::as_str).unwrap_or("");
            let es_op = d
                .get("is_submitter")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || (!autor.is_empty() && c_autor.eq_ignore_ascii_case(&autor));
            if !es_op {
                continue;
            }
            let body = d.get("body").and_then(Value::as_str).unwrap_or("");
            for r in extraer_repos(body) {
                if !encontrados
                    .iter()
                    .any(|e: &String| e.eq_ignore_ascii_case(&r))
                {
                    encontrados.push(r);
                }
            }
        }
    }
    let principal = encontrados.first().cloned();
    if let Some(e) = hist.entradas.iter_mut().find(|e| e.post_id == id) {
        e.comentarios_revisados = true;
        for r in encontrados {
            if !e.repos.iter().any(|x| x.eq_ignore_ascii_case(&r)) {
                e.repos.push(r);
            }
        }
        if e.repo_principal.is_none() {
            e.repo_principal = e.repos.first().cloned();
        }
    }
    guardar(ruta, &hist)?;
    Ok(principal)
}

/// Descarga la captura del post a la caché temporal de previews para enviarla al generador de paletas.
pub fn descargar_imagen_para_paleta(imagen_url: &str, post_id: &str) -> Result<PathBuf, String> {
    if !imagen_url.starts_with("https://") {
        return Err("Solo se permiten capturas por HTTPS.".into());
    }
    let id = validar_post_id(post_id).ok_or_else(|| "ID de post inválido".to_string())?;
    let clave = format!("unixporn_{id}");
    let dir = rutas::dir_previews();
    if let Some(p) = previews::buscar_en_cache(&dir, &clave) {
        return Ok(p);
    }
    let bytes = previews::descargar_preview_con_curl(imagen_url)?;
    previews::guardar_preview(&dir, &clave, &bytes)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir_temp(nombre: &str) -> PathBuf {
        let n = CONTADOR_TMP.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "gea-unixporn-test-{nombre}-{}-{n}",
            std::process::id()
        ))
    }

    #[test]
    fn extrae_etiquetas_de_titulo() {
        let tags = extraer_etiquetas("[Hyprland] Mi rice minimalista [OC] [Workflow] [KDE]");
        assert_eq!(tags, vec!["Hyprland", "OC", "Workflow", "KDE"]);
        assert_eq!(extraer_etiquetas("[niri] pruebas rápidas"), vec!["Niri"]);
        assert!(extraer_etiquetas("Sin corchetes").is_empty());
    }

    #[test]
    fn extrae_repos_validos_e_ignora_imagenes_y_externos() {
        let texto = r#"
Mira mi captura https://i.redd.it/abc123.png y el fondo https://example.com/foto.jpg
Dotfiles: (https://github.com/usuario/hypr-dots/tree/main/config),
Shell: https://codeberg.org/autor/mi-shell.git
GitLab: https://gitlab.com/equipo/tema-kde;
Ignorar: https://raw.githubusercontent.com/u/r/main/shot.png
Ignorar: https://github.com/sponsors/alguien
"#;
        let repos = extraer_repos(texto);
        assert_eq!(
            repos,
            vec![
                "https://github.com/usuario/hypr-dots",
                "https://codeberg.org/autor/mi-shell",
                "https://gitlab.com/equipo/tema-kde",
            ]
        );
    }

    #[test]
    fn parsea_feed_json_y_rss() {
        let json = r#"{
            "data": { "children": [
                { "data": {
                    "id": "abc123",
                    "title": "[Hyprland] Minimal [OC]",
                    "author": "david",
                    "permalink": "/r/unixporn/comments/abc123/minimal/",
                    "url": "https://i.redd.it/foto.png",
                    "selftext": "Dots en https://github.com/pilahito/dots",
                    "ups": 42,
                    "created_utc": 1700000100.0,
                    "stickied": false
                }},
                { "data": { "id": "pin1", "title": "Sticky", "stickied": true } }
            ]}
        }"#;
        let posts = parsear_feed_json(json, 1700000200).unwrap_or_default();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].post_id, "abc123");
        assert_eq!(posts[0].etiquetas, vec!["Hyprland", "OC"]);
        assert_eq!(
            posts[0].repo_principal.as_deref(),
            Some("https://github.com/pilahito/dots")
        );
        assert_eq!(
            posts[0].imagen_url.as_deref(),
            Some("https://i.redd.it/foto.png")
        );

        let rss = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>t3_xyz789</id>
    <title>[Niri] Escritorio suave</title>
    <author><name>/u/ana</name></author>
    <link href="https://www.reddit.com/r/unixporn/comments/xyz789/niri/"/>
    <content type="html">&lt;img src="https://i.redd.it/niri.jpg"/&gt; &lt;a href="https://codeberg.org/ana/niri-dots"&gt;dots&lt;/a&gt;</content>
  </entry>
</feed>"#;
        let rposts = parsear_feed_rss(rss, 1700000300).unwrap_or_default();
        assert_eq!(rposts.len(), 1);
        assert_eq!(rposts[0].post_id, "xyz789");
        assert_eq!(rposts[0].etiquetas, vec!["Niri"]);
        assert_eq!(
            rposts[0].repo_principal.as_deref(),
            Some("https://codeberg.org/ana/niri-dots")
        );
    }

    #[test]
    fn guardado_atomico_deduplicacion_y_conservacion_de_favoritos() {
        let base = dir_temp("hist");
        let ruta = base.join("unixporn_history.json");
        let mut hist = HistorialUnixporn::default();
        hist.config.max_entradas = 2;

        let p1 = PostUnixporn {
            post_id: "p1".into(),
            titulo: "[Hyprland] Antiguo fav".into(),
            autor: "a".into(),
            permalink: "https://www.reddit.com/r/unixporn/comments/p1/".into(),
            imagen_url: None,
            texto: String::new(),
            etiquetas: vec!["Hyprland".into()],
            repos: vec![],
            repo_principal: None,
            licencia_repo: None,
            votos: 10,
            fecha_publicacion: 100,
            fecha_detectado: 100,
            es_nuevo: true,
            favorito: false,
            comentarios_revisados: false,
        };
        let mut p2 = p1.clone();
        p2.post_id = "p2".into();
        p2.fecha_publicacion = 200;
        let mut p3 = p1.clone();
        p3.post_id = "p3".into();
        p3.fecha_publicacion = 300;

        let (n, a) = fusionar_entradas(&mut hist, vec![p1.clone()]);
        assert_eq!((n, a), (1, 0));
        assert!(marcar_favorito(&mut hist, "p1", true));

        let mut p1_upd = p1;
        p1_upd.votos = 99;
        let (n2, a2) = fusionar_entradas(&mut hist, vec![p1_upd, p2, p3]);
        assert_eq!((n2, a2), (2, 1));
        assert_eq!(hist.entradas.len(), 2);
        // p1 (favorito) sobrevive aunque sea el más antiguo; p2 cae.
        assert!(hist
            .entradas
            .iter()
            .any(|e| e.post_id == "p1" && e.favorito && e.votos == 99));
        assert!(hist.entradas.iter().any(|e| e.post_id == "p3"));

        guardar(&ruta, &hist).expect("debe guardar");
        let cargado = cargar(&ruta).expect("debe cargar");
        assert_eq!(cargado.entradas.len(), 2);
        assert_eq!(cargado.contar_nuevos(), 2);
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_symlink_al_cargar_y_guardar() {
        let base = dir_temp("symlink");
        fs::create_dir_all(&base).unwrap();
        let real = base.join("real.json");
        let enlace = base.join("unixporn_history.json");
        fs::write(&real, "{}").unwrap();
        std::os::unix::fs::symlink(&real, &enlace).unwrap();
        assert!(cargar(&enlace).is_err());
        assert!(guardar(&enlace, &HistorialUnixporn::default()).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn calcula_backoff_429_y_respeta_retry_after() {
        let (esp1, hasta1) = calcular_backoff_429(Some("120"), 0, 1000);
        assert_eq!(esp1, 120);
        assert_eq!(hasta1, 1120);

        let (esp2, hasta2) = calcular_backoff_429(None, 0, 1000);
        assert_eq!(esp2, 60);
        assert_eq!(hasta2, 1060);

        let (esp3, _) = calcular_backoff_429(None, 2, 1000);
        assert_eq!(esp3, 240);

        let (esp_max, _) = calcular_backoff_429(Some("99999"), 10, 1000);
        assert_eq!(esp_max, MAX_BACKOFF_SEGS);

        let mut h = HistorialUnixporn {
            ultimo_escaneo_unix: 1000,
            ..Default::default()
        };
        h.rate_limit.proximo_intento_unix = 5000;
        assert!(!debe_escanear(&h, 4000));
        assert!(debe_escanear(&h, 5000));
    }
}
