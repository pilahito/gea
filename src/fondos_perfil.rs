//! Fondos de pantalla dentro de un perfil guardado: se copia el archivo original de cada monitor
//! (nunca una captura de pantalla) y se vuelve a poner al aplicar el perfil.

use crate::fondos::{self, ConfigFondos, ItemFondo, TipoFondo};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Fondos anteriores a aplicar un perfil; viven en la copia de seguridad para poder revertirlos.
pub const ARCHIVO_PREVIOS: &str = "fondos-previos.json";

/// Por encima de este tamaño se guarda la ruta original en vez de duplicar el archivo.
const MAX_COPIA: u64 = 300 * 1024 * 1024;
const ANCHO: u32 = 640;
const ALTO: u32 = 360;

/// Interpreta `awww query`: `: DP-1: 2560x1440, …, currently displaying: image: /ruta.jpg`.
pub fn parsear_query(texto: &str) -> BTreeMap<String, PathBuf> {
    texto
        .lines()
        .filter_map(|l| {
            let (antes, ruta) = l.split_once("image: ")?;
            // `awww` antepone el espacio de nombres (vacío por defecto) y otro `:`.
            let monitor = antes
                .split(": ")
                .map(|s| s.trim_matches([':', ' ']))
                .find(|s| !s.is_empty())?;
            Some((monitor.to_string(), PathBuf::from(ruta.trim())))
        })
        .collect()
}

fn tipo_de(ruta: &Path) -> Option<TipoFondo> {
    let ext = ruta.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "avif" | "bmp" => Some(TipoFondo::Imagen),
        "gif" => Some(TipoFondo::Gif),
        "mp4" | "webm" | "mkv" | "mov" | "avi" => Some(TipoFondo::Video),
        _ => None,
    }
}

fn mpvpaper_activo() -> bool {
    Command::new("pgrep")
        .args(["-x", "mpvpaper"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Archivo que muestra ahora mismo cada monitor (`*` = todos, para fondos animados).
pub fn actuales() -> BTreeMap<String, PathBuf> {
    let mut mapa = BTreeMap::new();
    for bin in ["awww", "swww"] {
        if let Ok(o) = Command::new(bin).arg("query").output() {
            if o.status.success() {
                mapa = parsear_query(&String::from_utf8_lossy(&o.stdout));
                break;
            }
        }
    }
    let cfg = fondos::cargar_en(&fondos::ruta_config());
    if cfg.motor_activo.as_deref() == Some("mpvpaper") && mpvpaper_activo() {
        if let Some(video) = cfg.fondo_activo {
            if cfg.monitor == "*" || cfg.monitor.is_empty() {
                mapa.clear();
                mapa.insert("*".into(), video);
            } else {
                mapa.insert(cfg.monitor, video);
            }
        }
    }
    mapa.retain(|_, r| r.is_file() && tipo_de(r).is_some());
    mapa
}

/// Copia los fondos a la carpeta del perfil. Devuelve monitor → nombre de archivo guardado.
pub fn guardar(
    carpeta: &Path,
    origen: &BTreeMap<String, PathBuf>,
) -> Result<BTreeMap<String, String>, String> {
    let mut hechos: BTreeMap<&PathBuf, String> = BTreeMap::new();
    let mut r = BTreeMap::new();
    for (monitor, ruta) in origen {
        let guardado = match hechos.get(ruta) {
            Some(n) => n.clone(),
            None => {
                let tam = fs::metadata(ruta).map_err(|e| e.to_string())?.len();
                let n = if tam > MAX_COPIA {
                    ruta.to_string_lossy().into_owned()
                } else {
                    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("png");
                    let n = format!("fondo-{}.{}", hechos.len() + 1, ext.to_ascii_lowercase());
                    fs::copy(ruta, carpeta.join(&n))
                        .map_err(|e| format!("no se pudo guardar el fondo de {monitor}: {e}"))?;
                    n
                };
                hechos.insert(ruta, n.clone());
                n
            }
        };
        r.insert(monitor.clone(), guardado);
    }
    Ok(r)
}

/// Ruta real de un fondo guardado; rechaza nombres que salgan de la carpeta del perfil.
pub fn resolver(carpeta: &Path, guardado: &str) -> Option<PathBuf> {
    let p = Path::new(guardado);
    let ruta = if p.is_absolute() {
        p.to_path_buf()
    } else if p.components().count() == 1 && !guardado.starts_with('.') {
        carpeta.join(p)
    } else {
        return None;
    };
    fs::symlink_metadata(&ruta)
        .is_ok_and(|m| m.is_file())
        .then_some(ruta)
}

fn abrir_imagen(ruta: &Path, carpeta: &Path) -> Option<image::DynamicImage> {
    if tipo_de(ruta)? == TipoFondo::Imagen {
        return image::ImageReader::open(ruta)
            .ok()?
            .with_guessed_format()
            .ok()?
            .decode()
            .ok();
    }
    // Vídeo o GIF: primer fotograma.
    let tmp = carpeta.join(".fotograma.png");
    let ok = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(ruta)
        .args(["-frames:v", "1"])
        .arg(&tmp)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let img = if ok { image::open(&tmp).ok() } else { None };
    let _ = fs::remove_file(&tmp);
    img
}

/// Miniatura de la tarjeta hecha con los propios fondos, uno al lado del otro si son distintos.
pub fn crear_miniatura(
    carpeta: &Path,
    destino: &Path,
    guardados: &BTreeMap<String, String>,
) -> bool {
    let mut distintos: Vec<&String> = guardados.values().collect();
    distintos.sort();
    distintos.dedup();
    let imagenes: Vec<_> = distintos
        .iter()
        .filter_map(|g| abrir_imagen(&resolver(carpeta, g)?, carpeta))
        .collect();
    if imagenes.is_empty() {
        return false;
    }
    let mut lienzo = image::RgbaImage::new(ANCHO, ALTO);
    let ancho = ANCHO / imagenes.len() as u32;
    for (i, img) in imagenes.iter().enumerate() {
        let trozo = img
            .resize_to_fill(ancho, ALTO, image::imageops::FilterType::Triangle)
            .to_rgba8();
        image::imageops::replace(&mut lienzo, &trozo, i64::from(ancho) * i as i64, 0);
    }
    lienzo.save(destino).is_ok()
}

/// Pone cada fondo en su monitor. Si ninguno de los monitores guardados existe hoy,
/// usa el primero en todos. Devuelve los avisos de lo que no se pudo poner.
pub fn aplicar(fondos_monitor: &BTreeMap<String, PathBuf>) -> Vec<String> {
    let ruta_cfg = fondos::ruta_config();
    let mut cfg: ConfigFondos = fondos::cargar_en(&ruta_cfg);
    let monitor_original = cfg.monitor.clone();
    let mut avisos = Vec::new();
    for (monitor, ruta) in repartir(fondos_monitor, &fondos::listar_monitores()) {
        let Some(tipo) = tipo_de(&ruta) else {
            avisos.push(format!("{monitor}: formato no reconocido"));
            continue;
        };
        cfg.monitor = monitor.clone();
        let item = ItemFondo {
            id: ruta.to_string_lossy().into_owned(),
            nombre: ruta
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ruta,
            tipo,
            carpeta: String::new(),
        };
        if let Err(e) = fondos::aplicar_fondo(&item, &mut cfg) {
            avisos.push(format!("{monitor}: {e}"));
        }
    }
    cfg.monitor = monitor_original;
    if let Err(e) = fondos::guardar_en(&ruta_cfg, &cfg) {
        avisos.push(e);
    }
    avisos
}

/// Orden de aplicación: imágenes antes que animados, porque poner una imagen los detiene.
fn repartir(guardados: &BTreeMap<String, PathBuf>, monitores: &[String]) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = guardados
        .iter()
        .filter(|(m, _)| monitores.contains(m))
        .map(|(m, r)| (m.clone(), r.clone()))
        .collect();
    if v.is_empty() {
        v.extend(guardados.values().next().map(|r| ("*".into(), r.clone())));
    }
    v.sort_by_key(|(_, r)| tipo_de(r) != Some(TipoFondo::Imagen));
    v
}

/// Anota en la copia de seguridad los fondos que había antes de aplicar un perfil.
pub fn anotar_previos(copia: &Path) -> Result<(), String> {
    crate::biblioteca::guardar_json(&copia.join(ARCHIVO_PREVIOS), &actuales())
}

/// Al revertir una copia, devuelve también los fondos anotados (si los hay).
pub fn restaurar_previos(copia: &Path) {
    crate::capa_personal::restaurar_shell(copia);
    let previos = fs::read(copia.join(ARCHIVO_PREVIOS))
        .ok()
        .and_then(|b| serde_json::from_slice::<BTreeMap<String, PathBuf>>(&b).ok());
    if let Some(mut m) = previos {
        m.retain(|_, r| r.is_file());
        if !m.is_empty() {
            let _ = aplicar(&m);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_un_fondo_por_monitor() {
        let m = parsear_query(
            ": HDMI-A-1: 1920x1080, scale: 1, currently displaying: image: /a b/uno.jpg\nDP-1: 2560x1440, scale: 1, currently displaying: image: /dos.png\nHDMI-A-2: 1x1, scale: 1, currently displaying: color: 000000\n",
        );
        assert_eq!(m.len(), 2);
        assert_eq!(m["HDMI-A-1"], PathBuf::from("/a b/uno.jpg"));
        assert_eq!(m["DP-1"], PathBuf::from("/dos.png"));
    }

    #[test]
    fn guarda_originales_y_compone_miniatura_de_dos_pantallas() {
        let d = std::env::temp_dir().join(format!("gea-fp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let perfil = d.join("perfil");
        fs::create_dir_all(&perfil).unwrap();
        let (a, b) = (d.join("a.png"), d.join("b.png"));
        for (r, c) in [(&a, [255, 0, 0, 255]), (&b, [0, 0, 255, 255])] {
            image::RgbaImage::from_pixel(32, 18, image::Rgba(c))
                .save(r)
                .unwrap();
        }
        let origen = BTreeMap::from([("DP-1".into(), a.clone()), ("HDMI-A-1".into(), b)]);
        let g = guardar(&perfil, &origen).unwrap();
        assert_ne!(g["DP-1"], g["HDMI-A-1"]);
        let copia = resolver(&perfil, &g["DP-1"]).unwrap();
        assert_eq!(fs::read(copia).unwrap(), fs::read(&a).unwrap());
        assert!(crear_miniatura(&perfil, &perfil.join("preview.png"), &g));
        let img = image::open(perfil.join("preview.png")).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(10, 10).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(600, 10).0, [0, 0, 255, 255]);
        assert!(resolver(&perfil, "../a.png").is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sin_monitores_conocidos_usa_todos_y_deja_animados_al_final() {
        let g = BTreeMap::from([
            ("DP-1".to_string(), PathBuf::from("/v.mp4")),
            ("HDMI-A-1".to_string(), PathBuf::from("/i.png")),
        ]);
        let hoy = ["*", "DP-1", "HDMI-A-1"].map(String::from);
        assert_eq!(repartir(&g, &hoy)[0].0, "HDMI-A-1");
        assert_eq!(repartir(&g, &["*".into(), "eDP-1".into()])[0].0, "*");
    }
}
