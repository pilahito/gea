//! Cursores del ratón: los instalados, los de proyectos descargados y los paquetes ya listos que
//! publican sus autores en GitHub. Usarlos es reversible y nunca toca carpetas del sistema.

use crate::{
    complementos::{self, Clase},
    idioma::dos,
    preview, rutas,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Proyectos con paquetes para Linux en su última versión publicada.
pub const PROYECTOS: &[&str] = &[
    "ful1e5/Bibata_Cursor",
    "catppuccin/cursors",
    "ful1e5/BreezeX_Cursor",
    "ful1e5/Google_Cursor",
    "guillaumeboehm/Nordzy-cursors",
    "rose-pine/cursors",
];
const MAX_PAQUETE: u64 = 80 * 1024 * 1024;
const ESQUEMA: &str = "org.gnome.desktop.interface";

#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    pub nombre: String,
    pub carpeta: PathBuf,
    /// Ya está donde lo buscan las aplicaciones.
    pub instalado: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paquete {
    pub nombre: String,
    pub url: String,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize)]
struct Previo {
    tema: String,
    tamano: u32,
    archivos: Vec<Archivo>,
}

/// Un archivo cambiado: cómo estaba (`None` si no existía) y cómo lo dejó Gea.
#[derive(Serialize, Deserialize)]
struct Archivo {
    ruta: PathBuf,
    antes: Option<String>,
    despues: String,
}

fn casa() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn dir_usuario() -> Result<PathBuf, String> {
    Ok(complementos::datos_usuario()?.join("icons"))
}

fn ruta_indice() -> PathBuf {
    casa().join(".icons/default/index.theme")
}

fn ruta_previo() -> PathBuf {
    rutas::dir_datos().join("cursor-previo.json")
}

/// El nombre acaba en órdenes y archivos: solo caracteres inofensivos.
fn nombre_seguro(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 120
        && !n.starts_with(['.', '-'])
        && n.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

fn flecha(carpeta: &Path) -> Option<PathBuf> {
    ["left_ptr", "default", "arrow"]
        .into_iter()
        .map(|n| carpeta.join("cursors").join(n))
        .find(|p| p.is_file())
}

fn de_carpeta(dir: &Path) -> Vec<Cursor> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.filter_map(Result::ok)
        .filter_map(|e| {
            let nombre = e.file_name().into_string().ok()?;
            (nombre != "default" && nombre_seguro(&nombre) && flecha(&e.path()).is_some()).then(
                || Cursor {
                    nombre,
                    carpeta: e.path(),
                    instalado: true,
                },
            )
        })
        .collect()
}

/// Cursores que trae una carpeta (un proyecto descargado o un paquete abierto).
pub fn en_proyecto(repo: &Path) -> Vec<Cursor> {
    complementos::detectar(repo)
        .into_iter()
        .filter(|(p, c)| *c == Clase::Cursores && flecha(p).is_some())
        .filter_map(|(carpeta, _)| {
            let nombre = carpeta.file_name()?.to_str()?.to_string();
            nombre_seguro(&nombre).then_some(Cursor {
                nombre,
                carpeta,
                instalado: false,
            })
        })
        .collect()
}

/// Todos los que se pueden usar ya mismo: instalados y, después, los de tu biblioteca.
pub fn disponibles() -> Vec<Cursor> {
    let mut v = Vec::new();
    if let Ok(d) = dir_usuario() {
        v.extend(de_carpeta(&d));
    }
    v.extend(de_carpeta(&casa().join(".icons")));
    v.extend(de_carpeta(Path::new("/usr/share/icons")));
    v.sort_by_key(|c| c.nombre.to_lowercase());
    let mut nuevos: Vec<Cursor> = fs::read_dir(rutas::dir_datos().join("repos"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .flat_map(|e| en_proyecto(&e.path()))
        .collect();
    nuevos.sort_by_key(|c| c.nombre.to_lowercase());
    v.extend(nuevos);
    let mut vistos = std::collections::HashSet::new();
    v.retain(|c| vistos.insert(c.nombre.clone()));
    v
}

fn gsettings(args: &[&str]) -> Option<String> {
    let o = Command::new("gsettings").args(args).output().ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Cursor y tamaño en uso.
pub fn actual() -> (String, u32) {
    let tema = gsettings(&["get", ESQUEMA, "cursor-theme"])
        .map(|t| t.trim_matches('\'').to_string())
        .filter(|t| nombre_seguro(t))
        .unwrap_or_else(|| "default".into());
    let tamano = gsettings(&["get", ESQUEMA, "cursor-size"])
        .and_then(|t| t.parse().ok())
        .filter(|t| (8..=256).contains(t))
        .unwrap_or(24);
    (tema, tamano)
}

/// Copia un tema. Los enlaces entre cursores del mismo tema se conservan; cualquier otro enlace
/// se ignora, para que un paquete no pueda señalar a archivos ajenos.
fn copiar(origen: &Path, destino: &Path) -> Result<(), String> {
    fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    for e in fs::read_dir(origen).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let (de, a) = (e.path(), destino.join(e.file_name()));
        let t = e.file_type().map_err(|e| e.to_string())?;
        if t.is_dir() {
            copiar(&de, &a)?;
        } else if t.is_symlink() {
            let hacia = fs::read_link(&de).map_err(|e| e.to_string())?;
            let mut partes = hacia.components();
            if matches!(
                (partes.next(), partes.next()),
                (Some(std::path::Component::Normal(_)), None)
            ) {
                std::os::unix::fs::symlink(&hacia, &a).map_err(|e| e.to_string())?;
            }
        } else if t.is_file() {
            fs::copy(&de, &a).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Deja el tema en `~/.local/share/icons`. Si ya hay uno con ese nombre, no lo reemplaza.
pub fn instalar(c: &Cursor) -> Result<(), String> {
    let dir = dir_usuario()?;
    let destino = dir.join(&c.nombre);
    if c.instalado || fs::symlink_metadata(&destino).is_ok() {
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".gea-{}-{}", std::process::id(), c.nombre));
    let _ = fs::remove_dir_all(&tmp);
    let r = copiar(&c.carpeta, &tmp)
        .and_then(|()| fs::rename(&tmp, &destino).map_err(|e| e.to_string()));
    if r.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    r
}

fn activar(tema: &str, tamano: u32) -> Result<(), String> {
    if !nombre_seguro(tema) {
        return Err(dos("Nombre de cursor no válido.", "Invalid cursor name.").into());
    }
    // Aplicaciones GTK y portal.
    gsettings(&["set", ESQUEMA, "cursor-theme", tema]);
    // El compositor, en vivo.
    if preview::ruta_socket_hyprland().is_some() {
        let r = preview::hyprland_enviar(&format!("setcursor {tema} {tamano}"))?;
        if r.trim() != "ok" {
            return Err(r.trim().to_string());
        }
        // Lo que se abra a partir de ahora hereda el nuevo.
        let _ = preview::hyprland_enviar(&format!(
            "eval hl.env(\"XCURSOR_THEME\", \"{tema}\"); hl.env(\"HYPRCURSOR_THEME\", \"{tema}\")"
        ));
    }
    Ok(())
}

/// Claves que fijan el cursor en archivos de entorno, de GTK y del compositor.
const CLAVES: &[&str] = &["HYPRCURSOR_THEME", "XCURSOR_THEME", "gtk-cursor-theme-name"];

/// Archivos del usuario que pueden fijar un cursor al iniciar sesión.
fn archivos_con_cursor() -> Vec<PathBuf> {
    let c = casa().join(".config");
    let mut v: Vec<PathBuf> = [
        "uwsm/env",
        "uwsm/env-hyprland",
        "gtk-3.0/settings.ini",
        "gtk-4.0/settings.ini",
        "hypr/hyprland.lua",
        "hypr/hyprland.conf",
    ]
    .iter()
    .map(|r| c.join(r))
    .collect();
    v.extend(
        fs::read_dir(c.join("environment.d"))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "conf")),
    );
    v
}

/// Cambia el valor de las `CLAVES` que ya estén en el texto. No añade ninguna.
fn cambiar_valor(texto: &str, tema: &str) -> String {
    texto
        .split_inclusive('\n')
        .map(|l| cambiar_linea(l, tema).unwrap_or_else(|| l.to_string()))
        .collect()
}

fn cambiar_linea(l: &str, tema: &str) -> Option<String> {
    let limpia = l.trim_start();
    if limpia.starts_with('#') || limpia.starts_with("--") || limpia.starts_with(';') {
        return None;
    }
    let tras = CLAVES.iter().find_map(|k| l.find(k).map(|i| i + k.len()))?;
    let resto = &l[tras..];
    let inicio = resto.find(|c: char| !matches!(c, '"' | '\'' | '=' | ',' | ' ' | '\t'))?;
    let separador = &resto[..inicio];
    let signo = separador.find(['=', ','])?;
    let fin = match separador[signo..].chars().find(|c| matches!(c, '"' | '\'')) {
        Some(comilla) => resto[inicio..].find(comilla)?,
        None => resto[inicio..]
            .find(|c: char| c.is_whitespace() || c == '#')
            .unwrap_or(resto.len() - inicio),
    };
    let desde = tras + inicio;
    (fin > 0).then(|| format!("{}{tema}{}", &l[..desde], &l[desde + fin..]))
}

fn escribir(ruta: &Path, texto: &str) -> Result<(), String> {
    if let Some(d) = ruta.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    // Sobre el mismo archivo: conserva permisos y enlaces de quien guarda sus dotfiles aparte.
    fs::write(ruta, texto).map_err(|e| format!("{}: {e}", ruta.display()))
}

fn cambios(tema: &str) -> Vec<Archivo> {
    let mut v: Vec<Archivo> = archivos_con_cursor()
        .into_iter()
        .filter_map(|ruta| {
            let antes = fs::read_to_string(&ruta).ok()?;
            let despues = cambiar_valor(&antes, tema);
            (despues != antes).then_some(Archivo {
                ruta,
                antes: Some(antes),
                despues,
            })
        })
        .collect();
    // Tema por defecto: lo leen el compositor al arrancar y las aplicaciones X11.
    v.push(Archivo {
        ruta: ruta_indice(),
        antes: fs::read_to_string(ruta_indice()).ok(),
        despues: format!(
            "[Icon Theme]\nName=Default\nComment=Default Cursor Theme\nInherits={tema}\n"
        ),
    });
    v
}

/// Instala si hace falta y activa el cursor, ahora y en los próximos inicios de sesión.
pub fn usar(c: &Cursor) -> Result<(), String> {
    let (tema, tamano) = actual();
    instalar(c)?;
    let archivos = cambios(&c.nombre);
    activar(&c.nombre, tamano)?;
    if tema != c.nombre {
        let previo = Previo {
            tema,
            tamano,
            archivos,
        };
        let j = serde_json::to_string_pretty(&previo).map_err(|e| e.to_string())?;
        escribir(&ruta_previo(), &j)?;
        for a in &previo.archivos {
            escribir(&a.ruta, &a.despues)?;
        }
    }
    Ok(())
}

pub fn hay_previo() -> bool {
    ruta_previo().is_file()
}

/// Vuelve al cursor que había antes del último cambio.
pub fn volver() -> Result<String, String> {
    let t = fs::read_to_string(ruta_previo())
        .map_err(|_| dos("No hay cursor anterior.", "No previous cursor."))?;
    let p: Previo = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    activar(&p.tema, p.tamano)?;
    for a in &p.archivos {
        let ahora = fs::read_to_string(&a.ruta).unwrap_or_default();
        match &a.antes {
            // Nadie lo ha tocado desde entonces: vuelve tal cual estaba.
            Some(antes) if ahora == a.despues => escribir(&a.ruta, antes)?,
            // Se editó después: solo se cambia el cursor.
            Some(_) => escribir(&a.ruta, &cambiar_valor(&ahora, &p.tema))?,
            None if ahora == a.despues => {
                let _ = fs::remove_file(&a.ruta);
            }
            None => {}
        }
    }
    let _ = fs::remove_file(ruta_previo());
    Ok(p.tema)
}

// ---------- paquetes publicados ----------

fn curl(url: &str, segundos: &str, max: u64) -> Result<Vec<u8>, String> {
    let o = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https"])
        .args(["-m", segundos, "--max-filesize", &max.to_string()])
        .args(["-H", "User-Agent: Gea", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    if o.stdout.len() as u64 > max {
        return Err(dos("El paquete es demasiado grande.", "The package is too big.").into());
    }
    Ok(o.stdout)
}

/// ¿Es un paquete de cursores para Linux?
fn sirve(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    [".tar.xz", ".tar.gz", ".tar.zst", ".zip"]
        .iter()
        .any(|e| n.ends_with(e))
        && !["windows", "macos", "bitmaps", "hyprcursor", "source"]
            .iter()
            .any(|m| n.contains(m))
}

fn leer_paquetes(json: &str, proyecto: &str) -> Result<Vec<Paquete>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let base = format!("https://github.com/{proyecto}/releases/download/");
    Ok(v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let p = Paquete {
                nombre: a["name"].as_str()?.to_string(),
                url: a["browser_download_url"].as_str()?.to_string(),
                bytes: a["size"].as_u64()?,
            };
            (sirve(&p.nombre) && p.url.starts_with(&base) && p.bytes <= MAX_PAQUETE).then_some(p)
        })
        .collect())
}

/// Paquetes para Linux de la última versión de uno de los `PROYECTOS`.
pub fn paquetes(proyecto: &str) -> Result<Vec<Paquete>, String> {
    if !PROYECTOS.contains(&proyecto) {
        return Err(dos("Proyecto desconocido.", "Unknown project.").into());
    }
    let url = format!("https://api.github.com/repos/{proyecto}/releases/latest");
    let t = curl(&url, "20", 8 * 1024 * 1024)?;
    leer_paquetes(&String::from_utf8_lossy(&t), proyecto)
}

/// Descarga un paquete e instala los cursores que trae. Devuelve sus nombres; no los activa.
pub fn descargar(p: &Paquete) -> Result<Vec<String>, String> {
    let dir = rutas::dir_cache().join(format!("cursores-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let abierto = dir.join("abierto");
    fs::create_dir_all(&abierto).map_err(|e| e.to_string())?;
    let r = (|| {
        let archivo = dir.join("paquete");
        fs::write(&archivo, curl(&p.url, "180", MAX_PAQUETE)?).map_err(|e| e.to_string())?;
        // Ninguno de los dos extrae rutas absolutas ni con «..».
        let mut c = if p.nombre.to_lowercase().ends_with(".zip") {
            let mut c = Command::new("unzip");
            c.arg("-q").arg(&archivo).arg("-d").arg(&abierto);
            c
        } else {
            let mut c = Command::new("tar");
            c.arg("--no-same-owner").arg("-xf").arg(&archivo);
            c.arg("-C").arg(&abierto);
            c
        };
        let o = c.output().map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        let v = en_proyecto(&abierto);
        if v.is_empty() {
            return Err(dos(
                "El paquete no trae cursores para Linux.",
                "The package has no Linux cursors.",
            )
            .to_string());
        }
        for c in &v {
            instalar(c)?;
        }
        Ok(v.into_iter().map(|c| c.nombre).collect())
    })();
    let _ = fs::remove_dir_all(&dir);
    r
}

// ---------- miniatura ----------

pub struct Dibujo {
    pub ancho: u32,
    pub alto: u32,
    /// ARGB de 32 bits, orden de bytes B G R A, con alfa premultiplicado.
    pub pixeles: Vec<u8>,
}

/// Dibujo de la flecha del tema, para enseñarlo antes de usarlo.
pub fn dibujo(c: &Cursor) -> Option<Dibujo> {
    let f = flecha(&c.carpeta)?;
    if fs::metadata(&f).ok()?.len() > 16 * 1024 * 1024 {
        return None;
    }
    leer_xcursor(&fs::read(f).ok()?, 48)
}

/// Formato Xcursor: cabecera, tabla de contenidos y trozos con una imagen cada uno.
fn leer_xcursor(d: &[u8], deseado: u32) -> Option<Dibujo> {
    const IMAGEN: u32 = 0xfffd_0002;
    let n = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            d.get(i..i.checked_add(4)?)?.try_into().ok()?,
        ))
    };
    if d.get(..4)? != b"Xcur" {
        return None;
    }
    let inicio = n(4)? as usize;
    let mut mejor: Option<(u32, usize)> = None;
    for i in 0..n(12)?.min(4096) as usize {
        let e = inicio.checked_add(i * 12)?;
        if n(e)? != IMAGEN {
            continue;
        }
        let distancia = n(e + 4)?.abs_diff(deseado);
        if mejor.is_none_or(|(m, _)| distancia < m) {
            mejor = Some((distancia, n(e + 8)? as usize));
        }
    }
    let p = mejor?.1;
    let (ancho, alto) = (n(p.checked_add(16)?)?, n(p.checked_add(20)?)?);
    if !(1..=512).contains(&ancho) || !(1..=512).contains(&alto) {
        return None;
    }
    let datos = p.checked_add(n(p)? as usize)?;
    let largo = (ancho * alto * 4) as usize;
    Some(Dibujo {
        ancho,
        alto,
        pixeles: d.get(datos..datos.checked_add(largo)?)?.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xcursor(tamanos: &[u32]) -> Vec<u8> {
        let mut d = b"Xcur".to_vec();
        for v in [16, 0x10000, tamanos.len() as u32] {
            d.extend(v.to_le_bytes());
        }
        let mut pos = 16 + 12 * tamanos.len() as u32;
        for t in tamanos {
            for v in [0xfffd_0002, *t, pos] {
                d.extend(v.to_le_bytes());
            }
            pos += 36 + t * t * 4;
        }
        for t in tamanos {
            for v in [36, 0xfffd_0002, *t, 1, *t, *t, 0, 0, 0] {
                d.extend(v.to_le_bytes());
            }
            d.extend(vec![*t as u8; (t * t * 4) as usize]);
        }
        d
    }

    #[test]
    fn dibuja_el_tamano_mas_cercano_y_aguanta_archivos_rotos() {
        let d = xcursor(&[24, 48, 96]);
        let i = leer_xcursor(&d, 48).unwrap();
        assert_eq!(
            (i.ancho, i.alto, i.pixeles.len(), i.pixeles[0]),
            (48, 48, 9216, 48)
        );
        for corte in [0, 3, 10, 30, 60, d.len() - 90 * 90 * 4 - 9000] {
            assert!(leer_xcursor(&d[..corte], 48).is_none());
        }
    }

    #[test]
    fn cambia_solo_el_valor_donde_ya_estaba() {
        for (antes, despues) in [
            (
                "export XCURSOR_THEME=\"Viejo\"\n",
                "export XCURSOR_THEME=\"Nuevo\"\n",
            ),
            (
                "HYPRCURSOR_THEME=Viejo # x\n",
                "HYPRCURSOR_THEME=Nuevo # x\n",
            ),
            ("gtk-cursor-theme-name=Viejo", "gtk-cursor-theme-name=Nuevo"),
            (
                "hl.env(\"XCURSOR_THEME\", \"Viejo\")\n",
                "hl.env(\"XCURSOR_THEME\", \"Nuevo\")\n",
            ),
            ("env = XCURSOR_THEME,Viejo\n", "env = XCURSOR_THEME,Nuevo\n"),
        ] {
            assert_eq!(cambiar_valor(antes, "Nuevo"), despues);
        }
        for igual in [
            "# export XCURSOR_THEME=Viejo\n",
            "export UWSM_FINALIZE_VARNAMES=\"A XCURSOR_THEME\"\n",
            "export XCURSOR_SIZE=24\n",
        ] {
            assert_eq!(cambiar_valor(igual, "Nuevo"), igual);
        }
    }

    #[test]
    fn copia_los_enlaces_internos_y_descarta_los_ajenos() {
        let d = std::env::temp_dir().join(format!("gea-cursores-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let t = d.join("repo/varios/Uno");
        fs::create_dir_all(t.join("cursors")).unwrap();
        fs::write(t.join("index.theme"), "[Icon Theme]\nName=Uno\n").unwrap();
        fs::write(t.join("cursors/left_ptr"), xcursor(&[24])).unwrap();
        std::os::unix::fs::symlink("left_ptr", t.join("cursors/arrow")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", t.join("cursors/malo")).unwrap();
        std::os::unix::fs::symlink("../../x", t.join("cursors/malo2")).unwrap();
        let v = en_proyecto(&d.join("repo"));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nombre, "Uno");
        copiar(&v[0].carpeta, &d.join("sale")).unwrap();
        assert!(d.join("sale/cursors/arrow").is_file());
        assert!(fs::symlink_metadata(d.join("sale/cursors/malo")).is_err());
        assert!(fs::symlink_metadata(d.join("sale/cursors/malo2")).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn solo_ofrece_paquetes_de_linux_del_propio_proyecto() {
        let base = "https://github.com/a/b/releases/download/v1";
        let j = format!(
            r#"{{"assets":[
            {{"name":"X.tar.xz","browser_download_url":"{base}/X.tar.xz","size":10}},
            {{"name":"X-Windows.zip","browser_download_url":"{base}/X-Windows.zip","size":10}},
            {{"name":"Y.zip","browser_download_url":"https://otro.example/Y.zip","size":10}}]}}"#
        );
        let v = leer_paquetes(&j, "a/b").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nombre, "X.tar.xz");
        assert!(!nombre_seguro("a'; rm") && !nombre_seguro("../x") && nombre_seguro("Bibata-Ice"));
    }
}
