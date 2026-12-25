//! Motor de fondos de pantalla para Gea (estilo Wallpaper Engine):
//! - Imágenes estáticas limpias con `awww` / `swww` (sin interferir con widgets de capa 0).
//! - Vídeos y GIFs animados acelerados por GPU con `mpvpaper` (`hwdec=auto-safe`, `--auto-pause`).
//! - Soporte de escenas de Steam Workshop (`431960`) vía `linux-wallpaperengine` si está instalado.
//! - Guarda `fondos.json` de forma atómica, rechaza symlinks y permite restaurar el fondo previo.

use crate::{biblioteca, juego, rutas};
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

/// Construye argumentos limpios para `mpvpaper` (GPU `hwdec=auto-safe` + `--auto-pause`).
pub fn argumentos_mpvpaper(ruta: &Path, cfg: &ConfigFondos) -> Vec<String> {
    let mut args = vec!["--layer".into(), "background".into()];
    if cfg.auto_pausa_juegos {
        args.push("--auto-pause".into());
    }
    let mut mpv_opts = vec!["hwdec=auto-safe".to_string(), "panscan=1.0".to_string()];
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
            let mut args = vec![
                "img",
                "--transition-type",
                "fade",
                "--transition-duration",
                "0.5",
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
}
