//! Motor de fondos de pantalla para Gea (estilo Wallpaper Engine):
//! - Imágenes estáticas limpias con `awww` / `swww` (sin interferir con widgets de capa 0).
//! - Vídeos y GIFs animados acelerados por GPU con `mpvpaper` (`hwdec=auto-safe`, `--auto-pause`).
//! - Soporte de escenas de Steam Workshop (`431960`) vía `linux-wallpaperengine` si está instalado.
//! - Guarda `fondos.json` de forma atómica, rechaza symlinks y permite restaurar el fondo previo.

use crate::{biblioteca, juego, paleta, rutas};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorFondo {
    Aww,
    Swww,
    Mpvpaper,
    Hyprpaper,
    LinuxWallpaperEngine,
}

impl MotorFondo {
    pub fn binario(self) -> &'static str {
        match self {
            Self::Aww => "awww",
            Self::Swww => "swww",
            Self::Mpvpaper => "mpvpaper",
            Self::Hyprpaper => "hyprpaper",
            Self::LinuxWallpaperEngine => "linux-wallpaperengine",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Aww => "awww",
            Self::Swww => "swww",
            Self::Mpvpaper => "mpvpaper (GPU)",
            Self::Hyprpaper => "hyprpaper",
            Self::LinuxWallpaperEngine => "linux-wallpaperengine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoFondo {
    Imagen,
    Video,
    Gif,
    EscenaWallpaperEngine,
}

impl TipoFondo {
    pub fn es_animado(self) -> bool {
        matches!(self, Self::Video | Self::Gif | Self::EscenaWallpaperEngine)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemFondo {
    pub id: String,
    pub nombre: String,
    pub ruta: PathBuf,
    pub tipo: TipoFondo,
    pub carpeta: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFondos {
    #[serde(default)]
    pub carpetas_extra: Vec<PathBuf>,
    #[serde(default = "monitor_todos")]
    pub monitor: String,
    #[serde(default = "si")]
    pub silenciar: bool,
    #[serde(default = "si")]
    pub bucle: bool,
    #[serde(default = "si")]
    pub auto_pausa_juegos: bool,
    #[serde(default = "fps_defecto")]
    pub fps_limite: u32,
    #[serde(default)]
    pub fondo_activo: Option<PathBuf>,
    #[serde(default)]
    pub motor_activo: Option<String>,
    #[serde(default)]
    pub fondo_anterior: Option<PathBuf>,
    #[serde(default = "transicion_defecto")]
    pub transicion: String,
    #[serde(default = "duracion_defecto")]
    pub transicion_duracion_ms: u32,
    #[serde(default = "ajuste_defecto")]
    pub ajuste_video: String,
    #[serde(default)]
    pub brillo: i32,
    #[serde(default)]
    pub contraste: i32,
    #[serde(default)]
    pub saturacion: i32,
    #[serde(default)]
    pub favoritos: Vec<String>,
    #[serde(default)]
    pub presentacion_activa: bool,
    #[serde(default = "intervalo_defecto")]
    pub presentacion_intervalo_min: u32,
    #[serde(default)]
    pub presentacion_aleatorio: bool,
    #[serde(default)]
    pub presentacion_solo_favoritos: bool,
    #[serde(default = "si")]
    pub presentacion_solo_imagenes: bool,
}

fn monitor_todos() -> String {
    "*".to_string()
}
fn si() -> bool {
    true
}
fn fps_defecto() -> u32 {
    30
}
fn transicion_defecto() -> String {
    "fade".to_string()
}
fn duracion_defecto() -> u32 {
    500
}
fn ajuste_defecto() -> String {
    "llenar".to_string()
}
fn intervalo_defecto() -> u32 {
    15
}

pub const TRANSICIONES_VALIDAS: &[&str] = &["fade", "wipe", "grow", "center", "random", "none"];
pub const MAX_FONDO_ONLINE_BYTES: usize = 30 * 1024 * 1024;
const USER_AGENT_GEA: &str = concat!(
    "Gea/",
    env!("CARGO_PKG_VERSION"),
    " (Linux; +https://github.com/pilahito/gea)"
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FondoOnline {
    pub id: String,
    pub url_imagen: String,
    pub url_miniatura: String,
    pub resolucion: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub categoria: String,
}

impl Default for ConfigFondos {
    fn default() -> Self {
        Self {
            carpetas_extra: Vec::new(),
            monitor: monitor_todos(),
            silenciar: true,
            bucle: true,
            auto_pausa_juegos: true,
            fps_limite: fps_defecto(),
            fondo_activo: None,
            motor_activo: None,
            fondo_anterior: None,
            transicion: transicion_defecto(),
            transicion_duracion_ms: duracion_defecto(),
            ajuste_video: ajuste_defecto(),
            brillo: 0,
            contraste: 0,
            saturacion: 0,
            favoritos: Vec::new(),
            presentacion_activa: false,
            presentacion_intervalo_min: intervalo_defecto(),
            presentacion_aleatorio: false,
            presentacion_solo_favoritos: false,
            presentacion_solo_imagenes: true,
        }
    }
}

pub fn ruta_config() -> PathBuf {
    rutas::ruta_fondos()
}

pub fn cargar_en(ruta: &Path) -> ConfigFondos {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return ConfigFondos::default();
    }
    fs::read(ruta)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_en(ruta: &Path, cfg: &ConfigFondos) -> Result<(), String> {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("fondos.json no puede ser un enlace simbólico.".into());
    }
    biblioteca::guardar_json(ruta, cfg)
}

fn existe_en_path(bin: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|d| d.join(bin).is_file())
}

pub fn detectar_motores() -> Vec<MotorFondo> {
    [
        MotorFondo::Aww,
        MotorFondo::Swww,
        MotorFondo::Mpvpaper,
        MotorFondo::Hyprpaper,
        MotorFondo::LinuxWallpaperEngine,
    ]
    .into_iter()
    .filter(|m| existe_en_path(m.binario()))
    .collect()
}

/// Devuelve `["*"]` más los nombres de salidas detectadas por `hyprctl monitors -j`.
pub fn listar_monitores() -> Vec<String> {
    let mut salidas = vec!["*".to_string()];
    if let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output() {
        if out.status.success() {
            if let Ok(arr) = serde_json::from_slice::<Vec<Value>>(&out.stdout) {
                for m in arr {
                    if let Some(n) = m.get("name").and_then(Value::as_str) {
                        if !n.is_empty() && !salidas.iter().any(|s| s == n) {
                            salidas.push(n.to_string());
                        }
                    }
                }
            }
        }
    }
    salidas
}

/// Carpetas estándar del usuario (sin rutas hardcodeadas).
pub fn carpetas_predeterminadas() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        home.join("Vídeos/Fondos-animados"),
        home.join("Videos/Fondos-animados"),
        home.join("Imágenes/Fondos"),
        home.join("Pictures/Wallpapers"),
        home.join(".local/share/wallpapers"),
        home.join(".local/share/Steam/steamapps/workshop/content/431960"),
    ]
}

fn clasificar_archivo(ruta: &Path) -> Option<TipoFondo> {
    let ext = ruta.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "webm" | "mkv" | "mov" => Some(TipoFondo::Video),
        "gif" => Some(TipoFondo::Gif),
        "png" | "jpg" | "jpeg" | "webp" => Some(TipoFondo::Imagen),
        _ => None,
    }
}

fn nombre_proyecto_we(dir: &Path) -> Option<String> {
    let json_path = dir.join("project.json");
    if !json_path.is_file() {
        return None;
    }
    let meta = fs::symlink_metadata(&json_path).ok()?;
    if meta.file_type().is_symlink() || meta.len() > 256 * 1024 {
        return None;
    }
    let v: Value = serde_json::from_str(&fs::read_to_string(&json_path).ok()?).ok()?;
    v.get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| dir.file_name().map(|s| s.to_string_lossy().into_owned()))
}

/// Dos sitios piden a la vez la misma miniatura: se crean de una en una.
static TURNO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Miniatura ligera (480 px) guardada en la caché: cargar los originales en 4K congelaría la
/// ventana. Para una imagen que no se puede reducir vale el original.
pub fn miniatura(item: &ItemFondo) -> Option<PathBuf> {
    let imagen = item.tipo == TipoFondo::Imagen;
    if item.tipo == TipoFondo::EscenaWallpaperEngine {
        return None;
    }
    let modificada = fs::metadata(&item.ruta)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let clave =
        crate::sha256::sha256_bytes(format!("{}|{modificada}", item.ruta.display()).as_bytes());
    let dir = rutas::dir_previews();
    let _ = fs::create_dir_all(&dir);
    let base = format!(
        "{}-{}",
        if imagen { "fondo" } else { "video" },
        &clave[..16.min(clave.len())]
    );
    let dest = dir.join(format!("{base}.jpg"));
    let _turno = TURNO.lock();
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.is_file()) {
        return Some(dest);
    }
    // El nombre temporal lleva el proceso: el panel y la ventana pueden crearla a la vez.
    let tmp = dir.join(format!(".{base}-{}.tmp.jpg", std::process::id()));
    let hecha = if imagen {
        gtk4::gdk_pixbuf::Pixbuf::from_file_at_scale(&item.ruta, 480, 270, true)
            .and_then(|p| p.savev(&tmp, "jpeg", &[("quality", "85")]))
            .is_ok()
    } else {
        ["1", "0"].iter().any(|segundo| {
            Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-ss", segundo, "-i"])
                .arg(&item.ruta)
                .args(["-vframes", "1", "-vf", "scale=480:-1"])
                .arg(&tmp)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
                && tmp.is_file()
        })
    };
    if hecha && fs::rename(&tmp, &dest).is_ok() {
        return Some(dest);
    }
    let _ = fs::remove_file(&tmp);
    imagen.then(|| item.ruta.clone())
}

/// Escanea carpetas locales (1 nivel de subcarpetas) ignorando symlinks y deduplicando rutas.
pub fn escanear_fondos(carpetas: &[PathBuf]) -> Vec<ItemFondo> {
    let mut vistas = BTreeSet::new();
    let mut items = Vec::new();
    for base in carpetas {
        let Ok(meta) = fs::symlink_metadata(base) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let ruta = entry.path();
            let Ok(m) = fs::symlink_metadata(&ruta) else {
                continue;
            };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                // Escena de Steam Workshop (Wallpaper Engine) con project.json
                if let Some(titulo) = nombre_proyecto_we(&ruta) {
                    if let Ok(canon) = fs::canonicalize(&ruta) {
                        if vistas.insert(canon.clone()) {
                            let id = canon
                                .file_name()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| titulo.clone());
                            items.push(ItemFondo {
                                id,
                                nombre: titulo,
                                ruta: canon,
                                tipo: TipoFondo::EscenaWallpaperEngine,
                                carpeta: "Steam Workshop".into(),
                            });
                        }
                    }
                    continue;
                }
                // Un nivel adicional (ej. ~/Imágenes/Fondos/TITAN)
                if let Ok(sub) = fs::read_dir(&ruta) {
                    for s in sub.flatten() {
                        agregar_archivo_fondo(&s.path(), &mut vistas, &mut items);
                    }
                }
            } else {
                agregar_archivo_fondo(&ruta, &mut vistas, &mut items);
            }
        }
    }
    // Animados y escenas primero, luego alfabético.
    items.sort_by(|a, b| {
        b.tipo
            .es_animado()
            .cmp(&a.tipo.es_animado())
            .then_with(|| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()))
    });
    items
}

fn agregar_archivo_fondo(ruta: &Path, vistas: &mut BTreeSet<PathBuf>, out: &mut Vec<ItemFondo>) {
    let Ok(m) = fs::symlink_metadata(ruta) else {
        return;
    };
    if m.file_type().is_symlink() || !m.is_file() {
        return;
    }
    let Some(tipo) = clasificar_archivo(ruta) else {
        return;
    };
    let Ok(canon) = fs::canonicalize(ruta) else {
        return;
    };
    if !vistas.insert(canon.clone()) {
        return;
    }
    let nombre = canon
        .file_stem()
        .or_else(|| canon.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let carpeta = canon
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.push(ItemFondo {
        id: canon.to_string_lossy().into_owned(),
        nombre,
        ruta: canon,
        tipo,
        carpeta,
    });
}

/// Comprueba si `mandara` está disponible en `PATH`.
pub fn mandara_disponible() -> bool {
    existe_en_path("mandara")
}

/// Abre Mandara Studio directamente en la sección Wallpaper sin bloquear Gea.
pub fn abrir_mandara_studio_wallpaper() -> Result<(), String> {
    if !mandara_disponible() {
        return Err("Mandara no está instalado en PATH.".into());
    }
    Command::new("setsid")
        .args(["-f", "mandara", "studio", "wallpaper"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("No se pudo abrir Mandara Studio: {e}"))?;
    Ok(())
}

/// Alterna un fondo en favoritos y devuelve `true` si quedó marcado.
pub fn alternar_favorito(cfg: &mut ConfigFondos, id: &str) -> bool {
    if let Some(pos) = cfg.favoritos.iter().position(|f| f == id) {
        cfg.favoritos.remove(pos);
        false
    } else {
        cfg.favoritos.push(id.to_string());
        true
    }
}

/// Indica si un fondo está marcado como favorito.
pub fn es_favorito(cfg: &ConfigFondos, id: &str) -> bool {
    cfg.favoritos.iter().any(|f| f == id)
}

/// Elige el siguiente fondo para la presentación automática respetando filtros.
/// Pure y testeable mediante `semilla`.
pub fn elegir_siguiente_fondo<'a>(
    items: &'a [ItemFondo],
    cfg: &ConfigFondos,
    semilla: u64,
) -> Option<&'a ItemFondo> {
    let candidatos: Vec<&ItemFondo> = items
        .iter()
        .filter(|it| {
            if cfg.presentacion_solo_imagenes && it.tipo != TipoFondo::Imagen {
                return false;
            }
            if cfg.presentacion_solo_favoritos && !es_favorito(cfg, &it.id) {
                return false;
            }
            true
        })
        .collect();
    if candidatos.is_empty() {
        return None;
    }
    if candidatos.len() == 1 {
        return Some(candidatos[0]);
    }
    let idx_actual = cfg
        .fondo_activo
        .as_ref()
        .and_then(|act| candidatos.iter().position(|it| &it.ruta == act));
    if cfg.presentacion_aleatorio {
        let mut idx = (semilla as usize) % candidatos.len();
        if Some(idx) == idx_actual {
            idx = (idx + 1) % candidatos.len();
        }
        Some(candidatos[idx])
    } else {
        let next = idx_actual.map_or(0, |i| (i + 1) % candidatos.len());
        Some(candidatos[next])
    }
}

/// Codifica texto para query string HTTP sin dependencias externas.
fn codificar_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// URL pública SFW (`purity=100`) de búsqueda en Wallhaven.
pub fn url_busqueda_wallhaven(consulta: &str, pagina: u32) -> String {
    let q = consulta.trim();
    let p = pagina.max(1);
    if q.is_empty() {
        format!("https://wallhaven.cc/api/v1/search?purity=100&sorting=toplist&page={p}")
    } else {
        let enc = codificar_query(q);
        format!("https://wallhaven.cc/api/v1/search?q={enc}&purity=100&sorting=relevance&page={p}")
    }
}

/// Parsea el JSON de la API v1 de Wallhaven descartando URLs inseguras o formatos no soportados.
pub fn parsear_respuesta_wallhaven(json: &str) -> Result<Vec<FondoOnline>, String> {
    let v: Value =
        serde_json::from_str(json).map_err(|e| format!("Respuesta online no válida: {e}"))?;
    let Some(arr) = v.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        if !id_online_seguro(id) {
            continue;
        }
        let Some(url_imagen) = item.get("path").and_then(Value::as_str) else {
            continue;
        };
        if !url_imagen.starts_with("https://") {
            continue;
        }
        let tipo_mime = item
            .get("file_type")
            .and_then(Value::as_str)
            .unwrap_or("image/jpeg")
            .to_string();
        if extension_desde_mime_o_url(&tipo_mime, url_imagen).is_none() {
            continue;
        }
        let url_miniatura = item
            .get("thumbs")
            .and_then(|t| t.get("large").or_else(|| t.get("original")))
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("https://"))
            .unwrap_or(url_imagen)
            .to_string();
        let resolucion = item
            .get("resolution")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let tamano_bytes = item.get("file_size").and_then(Value::as_u64).unwrap_or(0);
        let categoria = item
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("general")
            .to_string();
        out.push(FondoOnline {
            id: id.to_string(),
            url_imagen: url_imagen.to_string(),
            url_miniatura,
            resolucion,
            tipo_mime,
            tamano_bytes,
            categoria,
        });
    }
    Ok(out)
}

fn id_online_seguro(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn extension_desde_mime_o_url(mime: &str, url: &str) -> Option<&'static str> {
    match mime.to_ascii_lowercase().as_str() {
        "image/png" => return Some("png"),
        "image/jpeg" | "image/jpg" => return Some("jpg"),
        "image/webp" => return Some("webp"),
        _ => {}
    }
    let limpia = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    if limpia.ends_with(".png") {
        Some("png")
    } else if limpia.ends_with(".jpg") || limpia.ends_with(".jpeg") {
        Some("jpg")
    } else if limpia.ends_with(".webp") {
        Some("webp")
    } else {
        None
    }
}

/// Busca fondos en Wallhaven (SFW) usando `curl` con timeout y manejo limpio de `429`.
pub fn buscar_wallhaven(consulta: &str, pagina: u32) -> Result<Vec<FondoOnline>, String> {
    let url = url_busqueda_wallhaven(consulta, pagina);
    let out = Command::new("curl")
        .args([
            "-sS",
            "-L",
            "-m",
            "15",
            "-H",
            &format!("User-Agent: {USER_AGENT_GEA}"),
            "-w",
            "\n%{http_code}",
            &url,
        ])
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Error de red: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let cuerpo = String::from_utf8_lossy(&out.stdout);
    let (json, code_s) = cuerpo.rsplit_once('\n').unwrap_or((cuerpo.as_ref(), "0"));
    match code_s.trim() {
        "200" => parsear_respuesta_wallhaven(json),
        "429" => Err("Límite temporal de Wallhaven (HTTP 429). Espera unos segundos.".into()),
        other => Err(format!("Wallhaven devolvió HTTP {other}.")),
    }
}

/// Carpeta de destino para fondos descargados desde la pestaña Online.
pub fn carpeta_descargas_online() -> PathBuf {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return rutas::dir_datos().join("fondos-online");
    };
    let es = home.join("Imágenes");
    if es.is_dir() {
        es.join("Fondos").join("Gea-Online")
    } else {
        home.join("Pictures").join("Wallpapers").join("Gea-Online")
    }
}

/// Carpeta de destino para fondos generados localmente desde la pestaña Crear.
pub fn carpeta_creados() -> PathBuf {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return rutas::dir_datos().join("fondos-creados");
    };
    let es = home.join("Imágenes");
    if es.is_dir() {
        es.join("Fondos").join("Gea-Creados")
    } else {
        home.join("Pictures").join("Wallpapers").join("Gea-Creados")
    }
}

/// Devuelve la lista ordenada y sin duplicados de colecciones (subcarpetas) detectadas.
pub fn listar_colecciones(items: &[ItemFondo]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for it in items {
        let c = it.carpeta.trim();
        if !c.is_empty() {
            set.insert(c.to_string());
        }
    }
    set.into_iter().collect()
}

/// Filtra fondos por colección (`""` o `"*"` devuelve todos).
pub fn filtrar_por_coleccion<'a>(items: &'a [ItemFondo], coleccion: &str) -> Vec<&'a ItemFondo> {
    let c = coleccion.trim();
    if c.is_empty() || c == "*" {
        return items.iter().collect();
    }
    items.iter().filter(|it| it.carpeta == c).collect()
}

/// Estilos disponibles en el generador local de fondos PNG (Rust puro).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloFondoGenerado {
    Degradado,
    Aurora,
    Cyberpunk,
    Grano,
}

impl EstiloFondoGenerado {
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Degradado => "degradado",
            Self::Aurora => "aurora",
            Self::Cyberpunk => "cyberpunk",
            Self::Grano => "grano",
        }
    }
}

/// Parámetros de renderizado para la pestaña «Crear».
#[derive(Debug, Clone)]
pub struct ParamsGenerarFondo {
    pub estilo: EstiloFondoGenerado,
    pub ancho: u32,
    pub alto: u32,
    pub colores: [[u8; 3]; 3],
    pub nombre: String,
    pub semilla: u64,
}

/// Parsea un color hexadecimal `#RRGGBB` o `RRGGBB`.
pub fn parsear_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Formatea un color RGB a `#RRGGBB`.
pub fn rgb_a_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// Lee la paleta actual de Gea (personalizada o Vitreus), o devuelve grafito + azul acero.
pub fn paleta_actual_gea() -> [[u8; 3]; 3] {
    if let Some(bytes) =
        rutas::leer_con_fallback(&rutas::ruta_apariencia(), &rutas::ruta_apariencia_legado())
    {
        if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
            if let Some(p_val) = v.get("personalizada") {
                if let Ok(p) = serde_json::from_value::<paleta::Paleta>(p_val.clone()) {
                    return [
                        [p.tint.0, p.tint.1, p.tint.2],
                        [p.panel.0, p.panel.1, p.panel.2],
                        [p.mint.0, p.mint.1, p.mint.2],
                    ];
                }
            }
        }
    }
    if let Ok(p) = paleta::leer_vitreus() {
        return [
            [p.tint.0, p.tint.1, p.tint.2],
            [p.panel.0, p.panel.1, p.panel.2],
            [p.mint.0, p.mint.1, p.mint.2],
        ];
    }
    [[13, 17, 23], [22, 42, 74], [88, 166, 255]]
}

fn mezclar(a: [u8; 3], b: [u8; 3], t: f32) -> [f32; 3] {
    let u = t.clamp(0.0, 1.0);
    [
        a[0] as f32 + (b[0] as f32 - a[0] as f32) * u,
        a[1] as f32 + (b[1] as f32 - a[1] as f32) * u,
        a[2] as f32 + (b[2] as f32 - a[2] as f32) * u,
    ]
}

fn ruido_hash(mut x: u64) -> f32 {
    x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x & 0xFFFF) as f32) / 65535.0
}

fn a_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Genera un fondo PNG en memoria usando Rust puro (`image::RgbImage`).
pub fn renderizar_fondo_png(params: &ParamsGenerarFondo) -> Result<Vec<u8>, String> {
    if !(64..=3840).contains(&params.ancho) || !(64..=2160).contains(&params.alto) {
        return Err("Resolución fuera de rango permitido (64..3840 x 64..2160).".into());
    }
    let w = params.ancho;
    let h = params.alto;
    let [c0, c1, c2] = params.colores;
    let wf = (w.max(2) - 1) as f32;
    let hf = (h.max(2) - 1) as f32;
    let mut img = RgbImage::new(w, h);

    for (x, y, px) in img.enumerate_pixels_mut() {
        let nx = x as f32 / wf;
        let ny = y as f32 / hf;
        let n = (ruido_hash((y as u64) << 32 ^ (x as u64) ^ params.semilla) - 0.5) * 3.0;
        let rgb = match params.estilo {
            EstiloFondoGenerado::Degradado => {
                let t = (nx * 0.55 + ny * 0.45).clamp(0.0, 1.0);
                if t < 0.5 {
                    mezclar(c0, c1, t * 2.0)
                } else {
                    mezclar(c1, c2, (t - 0.5) * 2.0)
                }
            }
            EstiloFondoGenerado::Aurora => {
                let b1 = (-(nx - 0.28).powi(2) * 5.0 - (ny - 0.35).powi(2) * 6.5).exp();
                let wave = (nx * 6.2 + (ny * 2.5).sin() * 1.4).sin() * 0.5 + 0.5;
                let b2 =
                    (-(nx - 0.72).powi(2) * 4.5 - (ny - 0.62 + wave * 0.08).powi(2) * 5.5).exp();
                let base = mezclar(c0, c1, ny * 0.7 + nx * 0.2);
                [
                    base[0]
                        + (c1[0] as f32 - base[0]) * (b1 * 0.8)
                        + (c2[0] as f32 - base[0]) * (b2 * 0.75),
                    base[1]
                        + (c1[1] as f32 - base[1]) * (b1 * 0.8)
                        + (c2[1] as f32 - base[1]) * (b2 * 0.75),
                    base[2]
                        + (c1[2] as f32 - base[2]) * (b1 * 0.8)
                        + (c2[2] as f32 - base[2]) * (b2 * 0.75),
                ]
            }
            EstiloFondoGenerado::Cyberpunk => {
                let horiz = 0.58;
                if ny < horiz {
                    let t = ny / horiz;
                    let mut sky = mezclar(c0, c1, t * t);
                    let dx = (nx - 0.5) * (w as f32 / h as f32);
                    let dy = ny - 0.42;
                    let d = (dx * dx + dy * dy).sqrt();
                    let halo = (-d * 4.8).exp() * 0.45;
                    sky[0] += c2[0] as f32 * halo;
                    sky[1] += c2[1] as f32 * halo;
                    sky[2] += c2[2] as f32 * halo;
                    if d < 0.16 {
                        let scan = ((ny * 95.0).sin() > -0.35) || ny < 0.36;
                        if scan {
                            let sun = mezclar(c2, c1, ((ny - 0.26) / 0.32).clamp(0.0, 1.0));
                            sky = [sun[0], sun[1], sun[2]];
                        }
                    }
                    sky
                } else {
                    let p = ((ny - horiz) / (1.0 - horiz)).max(0.015);
                    let gx = (nx - 0.5) / (p * 0.85 + 0.15) * 4.0;
                    let gy = 1.0 / p * 1.4;
                    let lx = (gx.fract().abs() - 0.5).abs() > 0.46;
                    let ly = (gy.fract().abs() - 0.5).abs() > 0.45;
                    let glow = if lx || ly {
                        (1.0 - (1.0 - p) * 0.65) * 0.9
                    } else {
                        0.0
                    };
                    let line_horiz = if ny - horiz < 0.008 { 1.0 } else { 0.0 };
                    let k = (glow + line_horiz).clamp(0.0, 1.0);
                    let floor = mezclar(c0, c1, (1.0 - p) * 0.35);
                    [
                        floor[0] + (c2[0] as f32 - floor[0]) * k,
                        floor[1] + (c2[1] as f32 - floor[1]) * k,
                        floor[2] + (c2[2] as f32 - floor[2]) * k,
                    ]
                }
            }
            EstiloFondoGenerado::Grano => {
                let g_extra =
                    (ruido_hash(((y as u64) * 7919) ^ ((x as u64) * 104729) ^ params.semilla)
                        - 0.5)
                        * 16.0;
                let base = mezclar(c0, c1, ny * 0.6 + nx * 0.4);
                let vig = 1.0 - ((nx - 0.5).powi(2) + (ny - 0.5).powi(2)) * 0.35;
                let glow = (-(nx - 0.5).powi(2) * 3.0 - (ny - 0.45).powi(2) * 4.0).exp() * 0.25;
                [
                    (base[0] + c2[0] as f32 * glow) * vig + g_extra,
                    (base[1] + c2[1] as f32 * glow) * vig + g_extra,
                    (base[2] + c2[2] as f32 * glow) * vig + g_extra,
                ]
            }
        };
        *px = Rgb([a_u8(rgb[0] + n), a_u8(rgb[1] + n), a_u8(rgb[2] + n)]);
    }

    let mut out = Vec::new();
    let enc = PngEncoder::new(&mut out);
    enc.write_image(img.as_raw(), w, h, ExtendedColorType::Rgb8)
        .map_err(|e| format!("No se pudo codificar PNG: {e}"))?;
    Ok(out)
}

fn sanitizar_nombre_archivo(nombre: &str, estilo: EstiloFondoGenerado, semilla: u64) -> String {
    let limpio: String = nombre
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .take(48)
        .collect::<String>()
        .trim()
        .replace(' ', "-");
    if limpio.is_empty() {
        format!("gea-{}-{}", estilo.codigo(), semilla % 100_000)
    } else {
        limpio.to_lowercase()
    }
}

/// Genera un fondo PNG y lo guarda de forma atómica (`.tmp` + rename) validando symlinks.
pub fn crear_y_guardar_fondo(
    params: &ParamsGenerarFondo,
    destino_dir: &Path,
) -> Result<ItemFondo, String> {
    if fs::symlink_metadata(destino_dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("La carpeta de destino no puede ser un enlace simbólico.".into());
    }
    let bytes = renderizar_fondo_png(params)?;
    fs::create_dir_all(destino_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", destino_dir.display()))?;
    let slug = sanitizar_nombre_archivo(&params.nombre, params.estilo, params.semilla);
    let archivo = format!("{slug}.png");
    let destino = destino_dir.join(&archivo);
    if fs::symlink_metadata(&destino).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("El archivo de destino no puede ser un enlace simbólico.".into());
    }
    let tmp = destino_dir.join(format!(".{archivo}.tmp"));
    fs::write(&tmp, &bytes).map_err(|e| format!("No se pudo escribir temporal: {e}"))?;
    fs::rename(&tmp, &destino).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("No se pudo finalizar guardado: {e}")
    })?;
    let canon = fs::canonicalize(&destino).unwrap_or(destino);
    let carpeta = canon
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Gea-Creados".into());
    Ok(ItemFondo {
        id: canon.to_string_lossy().into_owned(),
        nombre: slug,
        ruta: canon,
        tipo: TipoFondo::Imagen,
        carpeta,
    })
}

/// Valida y guarda de forma atómica un fondo online descargado en `destino_dir`.
pub fn guardar_fondo_online_bytes(
    fondo: &FondoOnline,
    bytes: &[u8],
    destino_dir: &Path,
) -> Result<ItemFondo, String> {
    if !fondo.url_imagen.starts_with("https://") {
        return Err("Solo se permiten URLs HTTPS.".into());
    }
    if !id_online_seguro(&fondo.id) {
        return Err("Identificador de fondo no válido.".into());
    }
    let ext = extension_desde_mime_o_url(&fondo.tipo_mime, &fondo.url_imagen)
        .ok_or_else(|| "Formato de imagen no soportado.".to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_FONDO_ONLINE_BYTES {
        return Err("Tamaño de imagen fuera de los límites permitidos.".into());
    }
    if fs::symlink_metadata(destino_dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("La carpeta de destino no puede ser un enlace simbólico.".into());
    }
    fs::create_dir_all(destino_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", destino_dir.display()))?;
    let nombre_archivo = format!("wallhaven-{}.{ext}", fondo.id);
    let destino = destino_dir.join(&nombre_archivo);
    if fs::symlink_metadata(&destino).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("El archivo de destino no puede ser un enlace simbólico.".into());
    }
    let tmp = destino_dir.join(format!(".{nombre_archivo}.tmp"));
    fs::write(&tmp, bytes).map_err(|e| format!("No se pudo guardar temporal: {e}"))?;
    fs::rename(&tmp, &destino).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("No se pudo finalizar guardado: {e}")
    })?;
    let canon = fs::canonicalize(&destino).unwrap_or(destino);
    Ok(ItemFondo {
        id: canon.to_string_lossy().into_owned(),
        nombre: format!("Wallhaven {}", fondo.id),
        ruta: canon,
        tipo: TipoFondo::Imagen,
        carpeta: "Gea-Online".into(),
    })
}

/// Descarga un fondo desde Wallhaven (HTTPS, máx. 30 MB) y lo guarda en `destino_dir`.
pub fn descargar_fondo_online(
    fondo: &FondoOnline,
    destino_dir: &Path,
) -> Result<ItemFondo, String> {
    if !fondo.url_imagen.starts_with("https://") {
        return Err("Solo se permiten URLs HTTPS.".into());
    }
    if !id_online_seguro(&fondo.id) {
        return Err("Identificador de fondo no válido.".into());
    }
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "-m",
            "30",
            "--max-filesize",
            &MAX_FONDO_ONLINE_BYTES.to_string(),
            "-H",
            &format!("User-Agent: {USER_AGENT_GEA}"),
            &fondo.url_imagen,
        ])
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Descarga fallida: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    guardar_fondo_online_bytes(fondo, &out.stdout, destino_dir)
}

/// Construye argumentos limpios para `mpvpaper` (GPU `hwdec=auto-safe`, ajuste, color y `--auto-pause`).
pub fn argumentos_mpvpaper(ruta: &Path, cfg: &ConfigFondos) -> Vec<String> {
    let mut args = vec!["--layer".into(), "background".into()];
    if cfg.auto_pausa_juegos {
        args.push("--auto-pause".into());
    }
    let fit = match cfg.ajuste_video.as_str() {
        "ajustar" => "keepaspect=yes panscan=0.0",
        "estirar" => "keepaspect=no",
        _ => "panscan=1.0",
    };
    let mut mpv_opts = vec!["hwdec=auto-safe".to_string(), fit.to_string()];
    if cfg.brillo != 0 {
        mpv_opts.push(format!("brightness={}", cfg.brillo.clamp(-50, 50)));
    }
    if cfg.contraste != 0 {
        mpv_opts.push(format!("contrast={}", cfg.contraste.clamp(-50, 50)));
    }
    if cfg.saturacion != 0 {
        mpv_opts.push(format!("saturation={}", cfg.saturacion.clamp(-50, 50)));
    }
    if cfg.silenciar {
        mpv_opts.push("no-audio".to_string());
    }
    if cfg.bucle {
        mpv_opts.push("loop".to_string());
    }
    let fps = cfg.fps_limite.clamp(10, 60);
    mpv_opts.push(format!("override-display-fps={fps}"));
    args.push("-o".into());
    args.push(mpv_opts.join(" "));
    let mon = if cfg.monitor.trim().is_empty() {
        "*"
    } else {
        cfg.monitor.trim()
    };
    args.push(mon.to_string());
    args.push(ruta.to_string_lossy().into_owned());
    args
}

/// Lee el fondo estático actual de `awww` (si está activo) para poder restaurarlo después.
pub fn consultar_fondo_actual_awww() -> Option<PathBuf> {
    let out = Command::new("awww").arg("query").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    for linea in txt.lines() {
        if let Some((_, ruta_s)) = linea.split_once("image:") {
            let p = PathBuf::from(ruta_s.trim());
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Detiene únicamente procesos de fondos animados (`mpvpaper` / `linux-wallpaperengine`)
/// del usuario actual (`SIGTERM`, sin `sudo`).
pub fn detener_animados() -> usize {
    let mut parados = 0usize;
    let uid = std::process::Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    for patron in ["mpvpaper", "linux-wallpaperengine"] {
        let mut cmd = Command::new("pkill");
        cmd.arg("-TERM");
        if !uid.is_empty() {
            cmd.args(["-u", &uid]);
        }
        cmd.args(["-x", patron])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if cmd.status().is_ok_and(|s| s.success()) {
            parados += 1;
        }
    }
    parados
}

/// Aplica un fondo de pantalla eligiendo automáticamente el motor correcto:
/// - Imagen estática → `awww` / `swww` (si no, `mpvpaper`).
/// - Vídeo o GIF → `mpvpaper` (GPU, nunca GIF pesado por `awww` para evitar parpadeos).
/// - Escena Wallpaper Engine → `linux-wallpaperengine`.
pub fn aplicar_fondo(item: &ItemFondo, cfg: &mut ConfigFondos) -> Result<String, String> {
    let meta = fs::symlink_metadata(&item.ruta)
        .map_err(|e| format!("No se pudo acceder a {}: {e}", item.ruta.display()))?;
    if meta.file_type().is_symlink() {
        return Err("Se rechaza enlace simbólico por seguridad.".into());
    }
    if cfg.fondo_anterior.is_none() {
        cfg.fondo_anterior = consultar_fondo_actual_awww();
    }

    match item.tipo {
        TipoFondo::Imagen => {
            detener_animados();
            let bin = if existe_en_path("awww") {
                "awww"
            } else if existe_en_path("swww") {
                "swww"
            } else {
                return Err("No se encontró awww ni swww para aplicar imágenes.".into());
            };
            let transicion = if TRANSICIONES_VALIDAS.contains(&cfg.transicion.as_str()) {
                cfg.transicion.as_str()
            } else {
                "fade"
            };
            let dur_s = format!(
                "{:.2}",
                (cfg.transicion_duracion_ms.clamp(100, 3000) as f32) / 1000.0
            );
            let mut args = vec![
                "img",
                "--transition-type",
                transicion,
                "--transition-duration",
                &dur_s,
            ];
            let mon = cfg.monitor.trim();
            if !mon.is_empty() && mon != "*" {
                args.push("--outputs");
                args.push(mon);
            }
            let ruta_s = item.ruta.to_string_lossy().into_owned();
            args.push(&ruta_s);
            let out = Command::new(bin)
                .args(&args)
                .output()
                .map_err(|e| format!("No se pudo ejecutar {bin}: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "{bin} falló: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            cfg.fondo_activo = Some(item.ruta.clone());
            cfg.motor_activo = Some(bin.to_string());
            Ok(format!("Aplicado con {bin}: {}", item.nombre))
        }
        TipoFondo::Video | TipoFondo::Gif => {
            if !existe_en_path("mpvpaper") {
                return Err(
                    "Instala mpvpaper para reproducir vídeos y GIFs animados sin parpadeos (sudo pacman -S mpvpaper)."
                        .into(),
                );
            }
            detener_animados();
            let args = argumentos_mpvpaper(&item.ruta, cfg);
            Command::new("setsid")
                .arg("-f")
                .arg("mpvpaper")
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("No se pudo iniciar mpvpaper: {e}"))?;
            cfg.fondo_activo = Some(item.ruta.clone());
            cfg.motor_activo = Some("mpvpaper".to_string());
            let aviso_juego = if juego::hay_juego() {
                " (juego detectado: auto-pausa activa)"
            } else {
                ""
            };
            Ok(format!(
                "Reproduciendo con mpvpaper (GPU): {}{aviso_juego}",
                item.nombre
            ))
        }
        TipoFondo::EscenaWallpaperEngine => {
            if !existe_en_path("linux-wallpaperengine") {
                return Err(
                    "Para escenas de Steam Workshop instala linux-wallpaperengine (AUR: linux-wallpaperengine-git)."
                        .into(),
                );
            }
            detener_animados();
            let mut cmd = Command::new("setsid");
            cmd.args(["-f", "linux-wallpaperengine", "--fps"]);
            cmd.arg(cfg.fps_limite.clamp(10, 60).to_string());
            if cfg.silenciar {
                cmd.arg("--silent");
            }
            let mon = cfg.monitor.trim();
            if !mon.is_empty() && mon != "*" {
                cmd.args(["--screen-root", mon]);
            }
            cmd.arg(&item.id)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("No se pudo iniciar linux-wallpaperengine: {e}"))?;
            cfg.fondo_activo = Some(item.ruta.clone());
            cfg.motor_activo = Some("linux-wallpaperengine".to_string());
            Ok(format!("Escena Wallpaper Engine iniciada: {}", item.nombre))
        }
    }
}

/// Detiene fondos animados activos y restaura el fondo estático previo si se conoce.
pub fn restaurar_anterior(cfg: &mut ConfigFondos) -> Result<String, String> {
    detener_animados();
    let Some(prev) = cfg.fondo_anterior.clone().filter(|p| p.is_file()) else {
        cfg.fondo_activo = None;
        cfg.motor_activo = None;
        return Ok("Fondos animados detenidos.".into());
    };
    let item = ItemFondo {
        id: prev.to_string_lossy().into_owned(),
        nombre: prev
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ruta: prev,
        tipo: TipoFondo::Imagen,
        carpeta: String::new(),
    };
    aplicar_fondo(&item, cfg)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir_tmp(nombre: &str) -> PathBuf {
        let s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!("gea-fondos-{nombre}-{s}"));
        let _ = fs::create_dir_all(&p);
        p
    }

    #[test]
    fn clasifica_y_escanea_fondos_e_ignora_symlinks() {
        let base = dir_tmp("scan");
        let vid = base.join("Noche.mp4");
        let img = base.join("paisaje.jpg");
        let gif = base.join("bucle.gif");
        let we_dir = base.join("123456");
        fs::create_dir_all(&we_dir).unwrap();
        fs::write(&vid, b"mp4").unwrap();
        fs::write(&img, b"jpg").unwrap();
        fs::write(&gif, b"gif").unwrap();
        fs::write(we_dir.join("project.json"), r#"{"title":"Neon Cyber"}"#).unwrap();
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&img, base.join("enlace.jpg"));

        let items = escanear_fondos(std::slice::from_ref(&base));
        assert_eq!(items.len(), 4);
        assert!(items
            .iter()
            .any(|i| i.tipo == TipoFondo::Video && i.nombre == "Noche"));
        assert!(items
            .iter()
            .any(|i| i.tipo == TipoFondo::Gif && i.nombre == "bucle"));
        assert!(items
            .iter()
            .any(|i| i.tipo == TipoFondo::Imagen && i.nombre == "paisaje"));
        assert!(items
            .iter()
            .any(|i| i.tipo == TipoFondo::EscenaWallpaperEngine && i.nombre == "Neon Cyber"));
        assert!(!items.iter().any(|i| i.nombre == "enlace"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn argumentos_mpvpaper_incluyen_gpu_autopause_y_fps() {
        let cfg = ConfigFondos {
            monitor: "DP-1".into(),
            silenciar: true,
            bucle: true,
            auto_pausa_juegos: true,
            fps_limite: 30,
            ..Default::default()
        };
        let args = argumentos_mpvpaper(Path::new("/tmp/a.mp4"), &cfg);
        assert!(args.contains(&"--auto-pause".to_string()));
        assert!(args.contains(&"--layer".to_string()));
        assert!(args.contains(&"background".to_string()));
        assert!(args.iter().any(|a| a.contains("hwdec=auto-safe")));
        assert!(args.iter().any(|a| a.contains("no-audio")));
        assert!(args.iter().any(|a| a.contains("override-display-fps=30")));
        assert!(args.contains(&"DP-1".to_string()));
    }

    #[test]
    fn config_guarda_carga_y_rechaza_symlink() {
        let base = dir_tmp("cfg");
        let ruta = base.join("fondos.json");
        let cfg = ConfigFondos {
            monitor: "HDMI-A-1".into(),
            fps_limite: 24,
            ..Default::default()
        };
        guardar_en(&ruta, &cfg).unwrap();
        let leido = cargar_en(&ruta);
        assert_eq!(leido.monitor, "HDMI-A-1");
        assert_eq!(leido.fps_limite, 24);
        #[cfg(unix)]
        {
            let link = base.join("link.json");
            let _ = std::os::unix::fs::symlink(&ruta, &link);
            assert!(guardar_en(&link, &cfg).is_err());
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn config_retrocompatible_con_json_antiguo() {
        let antiguo = r#"{"monitor":"DP-1","fps_limite":24}"#;
        let cfg: ConfigFondos = serde_json::from_str(antiguo).unwrap();
        assert_eq!(cfg.monitor, "DP-1");
        assert_eq!(cfg.fps_limite, 24);
        assert_eq!(cfg.transicion, "fade");
        assert_eq!(cfg.presentacion_intervalo_min, 15);
        assert!(cfg.presentacion_solo_imagenes);
    }

    #[test]
    fn argumentos_mpvpaper_aplican_ajuste_y_efectos() {
        let cfg = ConfigFondos {
            ajuste_video: "ajustar".into(),
            brillo: 10,
            contraste: -5,
            saturacion: 20,
            ..Default::default()
        };
        let args = argumentos_mpvpaper(Path::new("/tmp/x.mp4"), &cfg);
        let opts = args.join(" ");
        assert!(opts.contains("keepaspect=yes"));
        assert!(opts.contains("brightness=10"));
        assert!(opts.contains("contrast=-5"));
        assert!(opts.contains("saturation=20"));
    }

    #[test]
    fn favoritos_y_presentacion_filtran_y_rotan() {
        let a = ItemFondo {
            id: "/a.png".into(),
            nombre: "a".into(),
            ruta: PathBuf::from("/a.png"),
            tipo: TipoFondo::Imagen,
            carpeta: "f".into(),
        };
        let b = ItemFondo {
            id: "/b.png".into(),
            nombre: "b".into(),
            ruta: PathBuf::from("/b.png"),
            tipo: TipoFondo::Imagen,
            carpeta: "f".into(),
        };
        let v = ItemFondo {
            id: "/v.mp4".into(),
            nombre: "v".into(),
            ruta: PathBuf::from("/v.mp4"),
            tipo: TipoFondo::Video,
            carpeta: "f".into(),
        };
        let items = vec![a.clone(), b.clone(), v.clone()];
        let mut cfg = ConfigFondos::default();
        assert!(alternar_favorito(&mut cfg, &a.id));
        assert!(es_favorito(&cfg, &a.id));
        cfg.presentacion_solo_imagenes = true;
        cfg.fondo_activo = Some(a.ruta.clone());
        assert_eq!(elegir_siguiente_fondo(&items, &cfg, 0), Some(&b));
        cfg.fondo_activo = Some(b.ruta.clone());
        assert_eq!(elegir_siguiente_fondo(&items, &cfg, 0), Some(&a));
        cfg.presentacion_solo_favoritos = true;
        assert_eq!(elegir_siguiente_fondo(&items, &cfg, 9), Some(&a));
        cfg.presentacion_solo_favoritos = false;
        cfg.presentacion_aleatorio = true;
        assert_ne!(elegir_siguiente_fondo(&items, &cfg, 1), Some(&b));
    }

    #[test]
    fn parsea_wallhaven_y_rechaza_urls_inseguras() {
        assert!(url_busqueda_wallhaven("cyberpunk neon", 2).contains("q=cyberpunk+neon&purity=100"));
        let json = r#"{
            "data": [
                {
                    "id": "abc123",
                    "path": "https://w.wallhaven.cc/full/ab/wallhaven-abc123.png",
                    "thumbs": {"large": "https://th.wallhaven.cc/lg/ab/abc123.jpg"},
                    "resolution": "3840x2160",
                    "file_type": "image/png",
                    "file_size": 12345,
                    "category": "general"
                },
                {
                    "id": "inseguro",
                    "path": "http://w.wallhaven.cc/full/in/wallhaven-inseguro.png",
                    "file_type": "image/png"
                },
                {
                    "id": "../malo",
                    "path": "https://w.wallhaven.cc/full/ma/wallhaven-malo.png",
                    "file_type": "image/png"
                }
            ]
        }"#;
        let lista = parsear_respuesta_wallhaven(json).unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].id, "abc123");
        assert_eq!(lista[0].resolucion, "3840x2160");
    }

    #[test]
    fn guarda_fondo_online_y_rechaza_traversal() {
        let base = dir_tmp("online");
        let malo = FondoOnline {
            id: "../escape".into(),
            url_imagen: "https://w.wallhaven.cc/full/a/a.png".into(),
            url_miniatura: String::new(),
            resolucion: String::new(),
            tipo_mime: "image/png".into(),
            tamano_bytes: 4,
            categoria: "general".into(),
        };
        assert!(guardar_fondo_online_bytes(&malo, b"png!", &base).is_err());
        let bueno = FondoOnline {
            id: "ok99".into(),
            ..malo
        };
        let it = guardar_fondo_online_bytes(&bueno, b"pngdata", &base).unwrap();
        assert!(it.ruta.is_file());
        assert_eq!(it.tipo, TipoFondo::Imagen);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn listar_colecciones_y_filtrar_por_subcarpeta() {
        let items = vec![
            ItemFondo {
                id: "1".into(),
                nombre: "uno".into(),
                ruta: PathBuf::from("/f/Gea-Online/uno.png"),
                tipo: TipoFondo::Imagen,
                carpeta: "Gea-Online".into(),
            },
            ItemFondo {
                id: "2".into(),
                nombre: "dos".into(),
                ruta: PathBuf::from("/f/Gea-Creados/dos.png"),
                tipo: TipoFondo::Imagen,
                carpeta: "Gea-Creados".into(),
            },
            ItemFondo {
                id: "3".into(),
                nombre: "tres".into(),
                ruta: PathBuf::from("/f/Gea-Online/tres.png"),
                tipo: TipoFondo::Imagen,
                carpeta: "Gea-Online".into(),
            },
        ];
        assert_eq!(
            listar_colecciones(&items),
            vec!["Gea-Creados".to_string(), "Gea-Online".to_string()]
        );
        assert_eq!(filtrar_por_coleccion(&items, "").len(), 3);
        assert_eq!(filtrar_por_coleccion(&items, "*").len(), 3);
        let online = filtrar_por_coleccion(&items, "Gea-Online");
        assert_eq!(online.len(), 2);
        assert!(online.iter().all(|i| i.carpeta == "Gea-Online"));
    }

    #[test]
    fn parsea_hex_rgb_valido_e_invalido() {
        assert_eq!(parsear_hex_rgb("#58A6FF"), Some([88, 166, 255]));
        assert_eq!(parsear_hex_rgb("0d1117"), Some([13, 17, 23]));
        assert_eq!(parsear_hex_rgb("#12345"), None);
        assert_eq!(parsear_hex_rgb("zzzzzz"), None);
        assert_eq!(rgb_a_hex([13, 17, 23]), "#0D1117");
    }

    #[test]
    fn generador_local_crea_png_valido_en_los_4_estilos() {
        let base = dir_tmp("crear");
        for estilo in [
            EstiloFondoGenerado::Degradado,
            EstiloFondoGenerado::Aurora,
            EstiloFondoGenerado::Cyberpunk,
            EstiloFondoGenerado::Grano,
        ] {
            let p = ParamsGenerarFondo {
                estilo,
                ancho: 128,
                alto: 72,
                colores: [[13, 17, 23], [40, 26, 72], [88, 166, 255]],
                nombre: format!("test {}", estilo.codigo()),
                semilla: 42,
            };
            let item = crear_y_guardar_fondo(&p, &base).unwrap();
            let data = fs::read(&item.ruta).unwrap();
            assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert_eq!(item.tipo, TipoFondo::Imagen);
        }
        #[cfg(unix)]
        {
            let link = base.join("escape");
            let _ = std::os::unix::fs::symlink(&base, &link);
            let p = ParamsGenerarFondo {
                estilo: EstiloFondoGenerado::Degradado,
                ancho: 64,
                alto: 64,
                colores: [[0, 0, 0], [10, 10, 10], [20, 20, 20]],
                nombre: "nope".into(),
                semilla: 1,
            };
            assert!(crear_y_guardar_fondo(&p, &link).is_err());
        }
        let _ = fs::remove_dir_all(&base);
    }
}
