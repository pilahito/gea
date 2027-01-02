//! Iconos de la carpeta Escritorio sobre el fondo, para compositores que no los dibujan
//! (Hyprland, Sway, Niri…). La ventana la pinta Quickshell; Gea le da la lista.

use crate::{decoracion, idioma::dos, rutas};
use serde::Serialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const QML: &str = include_str!("../assets/escritorio.qml");
/// Marca de la línea que se añade a `hyprland.lua`.
const MARCA: &str = "-- gea-escritorio";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Icono {
    pub nombre: String,
    /// Nombre del tema de iconos o ruta absoluta de una imagen.
    pub icono: String,
    /// Icono genérico si el anterior no existe.
    pub reserva: &'static str,
    pub ruta: String,
    pub carpeta: bool,
    /// Es una aplicación que se lanza, no un archivo que se abre.
    pub lanzar: bool,
}

fn casa() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Carpeta Escritorio según `user-dirs.dirs`.
pub fn carpeta() -> PathBuf {
    let casa = casa();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| casa.join(".config"));
    fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let v = l.trim().strip_prefix("XDG_DESKTOP_DIR=")?.trim_matches('"');
                Some(match v.strip_prefix("$HOME/") {
                    Some(r) => casa.join(r),
                    None => PathBuf::from(v),
                })
            })
        })
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| casa.join("Desktop"))
}

/// Contenido de la carpeta: primero carpetas, luego aplicaciones y archivos, por nombre.
pub fn listar(dir: &Path, idioma: &str) -> Vec<Icono> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(u8, Icono)> = rd
        .filter_map(Result::ok)
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| icono_de(&e.path(), idioma))
        .collect();
    v.sort_by_key(|(orden, i)| (*orden, i.nombre.to_lowercase()));
    v.into_iter().map(|(_, i)| i).collect()
}

fn icono_de(ruta: &Path, idioma: &str) -> Option<(u8, Icono)> {
    let archivo = ruta.file_name()?.to_string_lossy().into_owned();
    let meta = fs::metadata(ruta);
    let texto_ruta = ruta.to_str()?.to_string();
    let ext = ruta
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let base = |nombre: String, icono: String, reserva, lanzar| Icono {
        nombre,
        icono,
        reserva,
        ruta: texto_ruta.clone(),
        carpeta: meta.as_ref().is_ok_and(|m| m.is_dir()),
        lanzar,
    };
    if meta.as_ref().is_ok_and(|m| m.is_dir()) {
        return Some((0, base(archivo, "folder".into(), "folder", false)));
    }
    if ext == "desktop" {
        // Igual que en otros escritorios: sin permiso de ejecución no se lanza nada.
        let fiable = meta
            .as_ref()
            .is_ok_and(|m| m.permissions().mode() & 0o100 != 0);
        let t = fs::read_to_string(ruta).unwrap_or_default();
        let nombre = campo(&t, &format!("Name[{idioma}]")).or_else(|| campo(&t, "Name"));
        return Some((
            1,
            base(
                nombre.unwrap_or(archivo),
                // Una imagen que ya no existe dejaría un hueco.
                campo(&t, "Icon")
                    .filter(|i| !i.starts_with('/') || Path::new(i).is_file())
                    .unwrap_or_else(|| "application-x-executable".into()),
                "application-x-executable",
                fiable,
            ),
        ));
    }
    let icono = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "gif" => texto_ruta.clone(),
        "mp4" | "mkv" | "webm" | "avi" | "mov" => "video-x-generic".into(),
        "mp3" | "flac" | "ogg" | "wav" | "opus" => "audio-x-generic".into(),
        "zip" | "gz" | "xz" | "zst" | "7z" | "rar" | "tar" => "package-x-generic".into(),
        "pdf" => "application-pdf".into(),
        _ => "text-x-generic".into(),
    };
    Some((2, base(archivo, icono, "text-x-generic", false)))
}

/// Valor de una clave en la sección `[Desktop Entry]`.
pub fn campo(texto: &str, clave: &str) -> Option<String> {
    texto
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with('['))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == clave))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn dir_qml() -> PathBuf {
    rutas::dir_datos().join("escritorio")
}

/// ¿Estos argumentos son los de la ventana de iconos? El relevo de paneles no debe tocarla.
pub fn es_propia(args: &[String]) -> bool {
    args.iter().any(|a| a.ends_with("/gea/escritorio"))
}

fn quickshell() -> Option<&'static str> {
    let path = std::env::var_os("PATH")?;
    ["quickshell", "qs"]
        .into_iter()
        .find(|p| std::env::split_paths(&path).any(|d| d.join(p).is_file()))
}

fn apagar() {
    if let Some(q) = quickshell() {
        let _ = Command::new(q)
            .args(["kill", "-p"])
            .arg(dir_qml())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Muestra los iconos ahora mismo (reinicia la ventana si ya estaba).
pub fn mostrar() -> Result<(), String> {
    let q = quickshell().ok_or(dos(
        "Para ver los iconos del escritorio instala quickshell.",
        "Install quickshell to show desktop icons.",
    ))?;
    let d = dir_qml();
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    fs::write(d.join("shell.qml"), QML).map_err(|e| e.to_string())?;
    apagar();
    let mut c = Command::new("setsid");
    c.arg("-f").arg(q).arg("-p").arg(&d);
    c.env(
        "GEA_BINARIO",
        std::env::current_exe().map_err(|e| e.to_string())?,
    );
    c.env(
        "GEA_ICONOS_MARGEN",
        decoracion::cargar_ajustes(&decoracion::ruta_ajustes())
            .iconos_margen
            .to_string(),
    );
    c.env("GEA_IDIOMA", crate::idioma::idioma_interfaz().codigo());
    if let Some(tema) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
    {
        c.env("QS_ICON_THEME", tema.trim().trim_matches('\''));
    }
    // No es del tema aunque arranque a la vez que él.
    // Si Quickshell se cae, que no salte su aviso encima de un juego.
    c.env("QS_DISABLE_CRASH_HANDLER", "1");
    c.env_remove(crate::relevo::MARCA)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Nombre para un archivo nuevo o renombrado: nunca una ruta.
fn nombre_valido(n: &str) -> Result<&str, String> {
    let n = n.trim();
    if n.is_empty() || n.len() > 200 || n.starts_with('.') || n.contains(['/', '\0', '\n']) {
        return Err(dos("Ese nombre no vale.", "That name is not valid.").into());
    }
    Ok(n)
}

pub fn crear_carpeta(dir: &Path, nombre: &str) -> Result<(), String> {
    fs::create_dir(dir.join(nombre_valido(nombre)?)).map_err(|e| e.to_string())
}

fn ocupado(p: &Path) -> Result<(), String> {
    if fs::symlink_metadata(p).is_ok() {
        return Err(dos("Ya hay algo con ese nombre.", "That name is taken.").into());
    }
    Ok(())
}

/// Documento vacío; sin extensión se le pone `.txt`. Devuelve el nombre final.
pub fn crear_documento(dir: &Path, nombre: &str) -> Result<String, String> {
    let mut n = nombre_valido(nombre)?.to_string();
    if Path::new(&n).extension().is_none() {
        n.push_str(".txt");
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(&n))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                dos("Ya hay algo con ese nombre.", "That name is taken.").to_string()
            }
            _ => e.to_string(),
        })?;
    Ok(n)
}

/// Mete un elemento del escritorio en una de sus carpetas, sin pisar nada.
pub fn meter(dir: &Path, ruta: &Path, carpeta: &Path) -> Result<(), String> {
    let aqui = |p: &Path| p.parent() == Some(dir) && fs::symlink_metadata(p).is_ok();
    if !aqui(ruta) || !aqui(carpeta) || !carpeta.is_dir() || ruta == carpeta {
        return Err(dos(
            "Eso no está en el escritorio.",
            "That is not on the desktop.",
        )
        .into());
    }
    let destino = carpeta.join(ruta.file_name().ok_or("?")?);
    ocupado(&destino)?;
    // `mv` también sabe pasar de un disco a otro; `-n` no sobrescribe.
    let o = Command::new("mv")
        .args(["-n", "-T", "--"])
        .arg(ruta)
        .arg(&destino)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

fn ruta_sitios() -> PathBuf {
    rutas::dir_config().join("escritorio-sitios.json")
}

/// Dónde ha dejado el usuario cada icono: pantalla → nombre de archivo → [columna, fila].
pub fn sitios() -> String {
    fs::read_to_string(ruta_sitios())
        .ok()
        .filter(|t| serde_json::from_str::<Sitios>(t).is_ok())
        .unwrap_or_else(|| "{}".into())
}

type Sitios = std::collections::BTreeMap<String, std::collections::BTreeMap<String, (u16, u16)>>;

pub fn guardar_sitios(json: &str) -> Result<(), String> {
    let s: Sitios = serde_json::from_str(json).map_err(|e| e.to_string())?;
    crate::biblioteca::guardar_json(&ruta_sitios(), &s)
}

/// Cambia el nombre de un elemento del escritorio. En un acceso directo cambia el que se ve,
/// no el del archivo, para que siga funcionando.
pub fn renombrar(dir: &Path, ruta: &Path, nombre: &str, idioma: &str) -> Result<(), String> {
    let nombre = nombre_valido(nombre)?;
    if ruta.parent() != Some(dir) || fs::symlink_metadata(ruta).is_err() {
        return Err(dos(
            "Eso no está en el escritorio.",
            "That is not on the desktop.",
        )
        .into());
    }
    if ruta.extension().is_some_and(|e| e == "desktop") {
        let t = fs::read_to_string(ruta).map_err(|e| e.to_string())?;
        return fs::write(ruta, con_nombre(&t, nombre, idioma)).map_err(|e| e.to_string());
    }
    let destino = dir.join(nombre);
    ocupado(&destino)?;
    fs::rename(ruta, destino).map_err(|e| e.to_string())
}

/// Ficha `.desktop` con otro nombre visible; las acciones de otras secciones no cambian.
fn con_nombre(texto: &str, nombre: &str, idioma: &str) -> String {
    let local = format!("Name[{idioma}]");
    let mut dentro = false;
    texto
        .lines()
        .map(|l| {
            if l.trim_start().starts_with('[') {
                dentro = l.trim() == "[Desktop Entry]";
            }
            match l.split_once('=') {
                Some((k, _)) if dentro && (k.trim() == "Name" || k.trim() == local) => {
                    format!("{k}={nombre}\n")
                }
                _ => format!("{l}\n"),
            }
        })
        .collect()
}

/// `hyprland.lua` con (o sin) la línea que enciende los iconos al iniciar sesión.
pub fn con_inicio(lua: &str, activo: bool) -> String {
    let mut r: String = lua
        .lines()
        .filter(|l| !l.ends_with(MARCA))
        .map(|l| format!("{l}\n"))
        .collect();
    if activo {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "gea".into());
        let orden = format!("'{}' desktop on", exe.replace('\'', "'\\''"));
        r.push_str(&format!(
            "hl.on(\"hyprland.start\", function() hl.exec_cmd({}) end) {MARCA}\n",
            crate::hyprlang::cadena(&orden)
        ));
    }
    r
}

/// Activa o quita los iconos: ahora, en los próximos inicios y en los próximos temas.
pub fn activar(activo: bool) -> Result<(), String> {
    if activo {
        mostrar()?;
    } else {
        apagar();
    }
    let ruta = decoracion::ruta_ajustes();
    let mut a = decoracion::cargar_ajustes(&ruta);
    a.iconos_escritorio = activo;
    decoracion::guardar_ajustes(&ruta, &a)?;
    let lua = casa().join(".config/hypr/hyprland.lua");
    let Ok(actual) = fs::read_to_string(&lua) else {
        return Ok(()); // Otro compositor: solo ahora y con los próximos temas.
    };
    let nuevo = con_inicio(&actual, activo);
    if nuevo == actual {
        return Ok(());
    }
    let respaldo = rutas::dir_datos().join("escritorio/hyprland.lua.antes");
    fs::create_dir_all(dir_qml()).map_err(|e| e.to_string())?;
    fs::write(&respaldo, &actual).map_err(|e| e.to_string())?;
    // Se escribe sobre el mismo archivo para respetar enlaces y permisos.
    fs::write(&lua, nuevo).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_carpetas_apps_y_archivos() {
        let d = std::env::temp_dir().join(format!("gea-escritorio-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("Juegos")).unwrap();
        fs::write(d.join(".oculto"), "").unwrap();
        fs::write(d.join("nota.txt"), "").unwrap();
        let app = d.join("a.desktop");
        fs::write(
            &app,
            "[Desktop Entry]\nName=Game\nName[es]=Juego\nIcon=steam\n[Desktop Action x]\nIcon=no\n",
        )
        .unwrap();
        let l = listar(&d, "es");
        let nombres: Vec<&str> = l.iter().map(|i| i.nombre.as_str()).collect();
        assert_eq!(nombres, ["Juegos", "Juego", "nota.txt"]);
        assert_eq!(l[1].icono, "steam");
        assert!(!l[1].lanzar, "sin permiso de ejecución no se lanza");
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(listar(&d, "en")[1].lanzar);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn renombra_sin_salir_de_la_carpeta_ni_pisar_nada() {
        let d = std::env::temp_dir().join(format!("gea-renombra-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        crear_carpeta(&d, "Uno").unwrap();
        crear_carpeta(&d, "Dos").unwrap();
        assert!(crear_carpeta(&d, "../fuera").is_err());
        assert!(renombrar(&d, &d.join("Uno"), "Dos", "es").is_err());
        assert!(renombrar(&d, Path::new("/etc/hosts"), "x", "es").is_err());
        renombrar(&d, &d.join("Uno"), "Tres", "es").unwrap();
        assert!(d.join("Tres").is_dir());
        assert_eq!(
            con_nombre(
                "[Desktop Entry]\nName=A\nName[es]=B\n[Desktop Action x]\nName=C\n",
                "Z",
                "es"
            ),
            "[Desktop Entry]\nName=Z\nName[es]=Z\n[Desktop Action x]\nName=C\n"
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn crea_y_mete_en_carpetas_sin_pisar_nada() {
        let d = std::env::temp_dir().join(format!("gea-mete-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("C")).unwrap();
        assert_eq!(crear_documento(&d, "ideas").unwrap(), "ideas.txt");
        assert!(crear_documento(&d, "ideas.txt").is_err());
        assert!(crear_documento(&d, "../x").is_err());
        let f = d.join("ideas.txt");
        fs::write(&f, "a").unwrap();
        fs::write(d.join("C/ideas.txt"), "otro").unwrap();
        assert!(meter(&d, &f, &d.join("C")).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "a");
        fs::remove_file(d.join("C/ideas.txt")).unwrap();
        meter(&d, &f, &d.join("C")).unwrap();
        assert!(!f.exists() && d.join("C/ideas.txt").is_file());
        assert!(meter(&d, Path::new("/etc/hosts"), &d.join("C")).is_err());
        assert!(meter(&d, &d.join("C"), &d.join("C")).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn la_linea_de_inicio_se_pone_una_vez_y_se_quita_entera() {
        let base = "hl.config({})\n";
        let uno = con_inicio(base, true);
        assert_eq!(con_inicio(&uno, true), uno);
        assert_eq!(con_inicio(&uno, false), base);
    }
}
