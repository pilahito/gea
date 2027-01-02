//! Menú de aplicaciones de Gea: la lista, lo que se usa más y lo que se puede hacer con cada una
//! (abrir, anclar al escritorio, ver dónde está, ocultar y desinstalar).

use crate::{actualizaciones, biblioteca, escritorio, estilo, idioma, idioma::dos, rutas};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const QML: &str = include_str!("../assets/aplicaciones.qml");

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Uso {
    veces: BTreeMap<String, u32>,
    favoritas: BTreeSet<String>,
    ocultas: BTreeSet<String>,
}

fn ruta_uso() -> PathBuf {
    rutas::dir_config().join("aplicaciones.json")
}

fn uso() -> Uso {
    match fs::read_to_string(ruta_uso()) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_default(),
        // La primera vez se hereda lo que rofi sabía: salen primero las de siempre.
        Err(_) => Uso {
            veces: fs::read_to_string(rutas::dir_cache().with_file_name("rofi3.druncache"))
                .map(|t| de_rofi(&t))
                .unwrap_or_default(),
            ..Uso::default()
        },
    }
}

/// Líneas «veces ficha.desktop».
fn de_rofi(t: &str) -> BTreeMap<String, u32> {
    t.lines()
        .filter_map(|l| {
            let (n, id) = l.trim().split_once(' ')?;
            Some((id.to_string(), n.parse().ok()?))
        })
        .collect()
}

fn cambiar(f: impl FnOnce(&mut Uso)) -> Result<(), String> {
    let mut u = uso();
    f(&mut u);
    biblioteca::guardar_json(&ruta_uso(), &u)
}

fn casa() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Carpetas de fichas `.desktop`, la del usuario primero: manda sobre las del sistema.
fn carpetas() -> Vec<PathBuf> {
    let datos = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| casa().join(".local/share"));
    let mut v = vec![
        datos.join("applications"),
        datos.join("flatpak/exports/share/applications"),
        "/var/lib/flatpak/exports/share/applications".into(),
    ];
    let sistema = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for d in std::env::split_paths(&sistema) {
        let d = d.join("applications");
        if !v.contains(&d) {
            v.push(d);
        }
    }
    v
}

fn fichas(dir: &Path, base: &Path, v: &mut Vec<(String, PathBuf)>) {
    for e in fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let p = e.path();
        if p.is_dir() {
            if dir == base {
                fichas(&p, base, v);
            }
        } else if p.extension().is_some_and(|x| x == "desktop") {
            if let Ok(r) = p.strip_prefix(base) {
                v.push((r.to_string_lossy().replace('/', "-"), p));
            }
        }
    }
}

fn grupo(categorias: &str) -> &'static str {
    let hay = |l: &[&str]| categorias.split(';').any(|c| l.contains(&c));
    if hay(&["Game"]) {
        "juegos"
    } else if hay(&["Network", "WebBrowser", "Chat"]) {
        "internet"
    } else if hay(&["AudioVideo", "Audio", "Video", "Graphics", "Photography"]) {
        "multimedia"
    } else if hay(&["Development", "IDE"]) {
        "desarrollo"
    } else if hay(&["Office", "Education", "TextEditor"]) {
        "oficina"
    } else {
        "sistema"
    }
}

fn listar(dirs: &[PathBuf], idioma: &str, u: &Uso) -> Vec<serde_json::Value> {
    let mut vistas = BTreeSet::new();
    let mut v = Vec::new();
    for d in dirs {
        let mut f = Vec::new();
        fichas(d, d, &mut f);
        for (id, ruta) in f {
            if !vistas.insert(id.clone()) {
                continue;
            }
            let t = fs::read_to_string(&ruta).unwrap_or_default();
            let c = |k: &str| escritorio::campo(&t, k);
            let oculta = ["NoDisplay", "Hidden"]
                .iter()
                .any(|k| c(k).as_deref() == Some("true"));
            if oculta || c("Type").is_some_and(|x| x != "Application") || u.ocultas.contains(&id) {
                continue;
            }
            let Some(nombre) = c(&format!("Name[{idioma}]")).or_else(|| c("Name")) else {
                continue;
            };
            let extra = [
                c("Name"),
                c("GenericName"),
                c(&format!("GenericName[{idioma}]")),
                c("Keywords"),
                c(&format!("Keywords[{idioma}]")),
            ];
            v.push(serde_json::json!({
                "id": id, "ruta": ruta, "nombre": nombre,
                "detalle": c(&format!("Comment[{idioma}]")).or_else(|| c("Comment")).unwrap_or_default(),
                "icono": c("Icon").unwrap_or_else(|| "application-x-executable".into()),
                "busca": extra.into_iter().flatten().collect::<Vec<_>>().join(" ").to_lowercase(),
                "grupo": grupo(&c("Categories").unwrap_or_default()),
                "favorita": u.favoritas.contains(&id),
                "veces": u.veces.get(&id).copied().unwrap_or(0),
                "anclada": anclada(&ruta).is_some(),
            }));
        }
    }
    v.sort_by_key(|a| {
        (
            !a["favorita"].as_bool().unwrap_or(false),
            std::cmp::Reverse(a["veces"].as_u64().unwrap_or(0)),
            a["nombre"].as_str().unwrap_or("").to_lowercase(),
        )
    });
    v
}

/// Solo se trabaja con fichas `.desktop` de las carpetas de aplicaciones o del escritorio.
fn ficha(ruta: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(ruta);
    let valida = p.extension().is_some_and(|e| e == "desktop")
        && p.is_file()
        && !ruta.contains("/../")
        && (p.starts_with(escritorio::carpeta()) || carpetas().iter().any(|d| p.starts_with(d)));
    valida
        .then_some(p)
        .ok_or_else(|| dos("Esa aplicación ya no está.", "That app is gone.").into())
}

fn id_de(p: &Path) -> String {
    carpetas()
        .iter()
        .find_map(|d| p.strip_prefix(d).ok())
        .unwrap_or_else(|| Path::new(p.file_name().unwrap_or_default()))
        .to_string_lossy()
        .replace('/', "-")
}

fn anclada(p: &Path) -> Option<PathBuf> {
    let d = escritorio::carpeta().join(p.file_name()?);
    fs::symlink_metadata(&d).is_ok().then_some(d)
}

fn anclar(p: &Path) -> Result<(), String> {
    if anclada(p).is_some() {
        return Ok(());
    }
    let d = escritorio::carpeta().join(p.file_name().ok_or("?")?);
    // Copia y no enlace: se puede renombrar en el escritorio sin tocar la original.
    fs::copy(p, &d).map_err(|e| e.to_string())?;
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

fn salida(bin: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(bin)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !t.is_empty()).then_some(t)
}

/// De dónde salió una aplicación, que decide cómo se quita.
#[derive(Debug, PartialEq)]
enum Origen {
    /// Orden para la terminal y nombre del paquete.
    Paquete(String, String),
    Steam(String),
    Epic,
    /// Solo hay un acceso directo; lo que ejecuta no lo gestiona nadie.
    Acceso,
}

fn nombre_seguro(n: &str) -> bool {
    !n.is_empty()
        && !n.starts_with('-')
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.+@:".contains(c))
}

fn de_enlace(exec: &str) -> Option<Origen> {
    if let Some(r) = exec.split("steam://rungameid/").nth(1) {
        let n: String = r.chars().take_while(char::is_ascii_digit).collect();
        return (!n.is_empty()).then_some(Origen::Steam(n));
    }
    exec.contains("com.epicgames.launcher://")
        .then_some(Origen::Epic)
}

fn origen(p: &Path) -> Origen {
    let t = fs::read_to_string(p).unwrap_or_default();
    if let Some(o) = de_enlace(&escritorio::campo(&t, "Exec").unwrap_or_default()) {
        return o;
    }
    // Una copia anclada en el escritorio lleva el mismo nombre que la instalada.
    let nombre = p.file_name().unwrap_or_default();
    let real = if p.starts_with(escritorio::carpeta()) {
        carpetas()
            .iter()
            .map(|d| d.join(nombre))
            .find(|x| x.is_file())
            .unwrap_or_else(|| p.to_path_buf())
    } else {
        p.to_path_buf()
    };
    let texto = real.to_string_lossy();
    if texto.contains("/flatpak/exports/") {
        let id = real
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if nombre_seguro(&id) {
            return Origen::Paquete(format!("flatpak uninstall {id}"), id);
        }
    }
    for (bin, args, orden) in [
        ("pacman", &["-Qoq"][..], "sudo pacman -Rs"),
        ("dpkg", &["-S"][..], "sudo apt remove"),
        ("rpm", &["-qf", "--qf", "%{NAME}"][..], "sudo dnf remove"),
    ] {
        let mut a = args.to_vec();
        a.push(&texto);
        if let Some(s) = salida(bin, &a) {
            let n = s
                .lines()
                .next()
                .unwrap_or("")
                .split(':')
                .next()
                .unwrap_or("");
            if nombre_seguro(n) {
                return Origen::Paquete(format!("{orden} {n}"), n.to_string());
            }
        }
    }
    Origen::Acceso
}

/// Lo que pasará si se acepta, para enseñarlo antes.
fn explicar(o: &Origen) -> String {
    match o {
        Origen::Paquete(_, n) => format!(
            "{} «{n}». {}",
            dos("Se desinstala el paquete", "This uninstalls the package"),
            dos(
                "Se abre una terminal y lo confirmas allí.",
                "A terminal opens and you confirm there."
            )
        ),
        Origen::Steam(_) => dos(
            "Steam te pedirá confirmar que quieres desinstalar el juego.",
            "Steam will ask you to confirm.",
        )
        .into(),
        Origen::Epic => dos(
            "Este juego lo gestiona Epic: se desinstala desde su biblioteca. Aquí solo se quita el acceso directo.",
            "Epic manages this game: uninstall it from its library. Only the shortcut is removed here.",
        )
        .into(),
        Origen::Acceso => dos(
            "No pertenece a ningún paquete. Se mueve el acceso directo a la papelera; los archivos del programa se quedan.",
            "It belongs to no package. The shortcut goes to the trash; the program's files stay.",
        )
        .into(),
    }
}

fn a_la_papelera(p: &Path) -> Result<(), String> {
    let o = Command::new("gio")
        .arg("trash")
        .arg(p)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().into())
    }
}

/// La terminal puede abrirse mientras se escribe en otra ventana, y los gestores de paquetes dan
/// Intro por un sí: antes hay que escribir una palabra.
fn guion_quitar(orden: &str, n: &str) -> String {
    let palabra = dos("quitar", "remove");
    format!(
        "echo '{} {n}'; echo; printf '%s' '{}'; read -r r; if [ \"$r\" = {palabra} ] && {orden}; then echo; echo '{}'; else echo; echo '{}'; fi; read -r _",
        dos("Desinstalar", "Uninstall"),
        dos(
            "Escribe quitar y pulsa Intro para seguir (solo Intro cancela): ",
            "Type remove and press Enter to go on (Enter alone cancels): "
        ),
        dos("Desinstalado. Pulsa Intro para cerrar.", "Uninstalled. Press Enter to close."),
        dos("No se ha desinstalado nada. Pulsa Intro para cerrar.", "Nothing was uninstalled. Press Enter to close."),
    )
}

fn desinstalar(p: &Path) -> Result<(), String> {
    match origen(p) {
        Origen::Paquete(orden, n) => actualizaciones::en_terminal(&guion_quitar(&orden, &n)),
        Origen::Steam(n) => lanzar("xdg-open", &[&format!("steam://uninstall/{n}")]),
        Origen::Epic | Origen::Acceso => a_la_papelera(p),
    }
}

fn lanzar(bin: &str, args: &[&str]) -> Result<(), String> {
    Command::new("setsid")
        .arg("-f")
        .arg(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Programa de una línea `Exec`, sin comillas, variables ni `env`.
fn programa(exec: &str) -> Option<String> {
    let mut trozos = Vec::new();
    let (mut actual, mut dentro) = (String::new(), false);
    for c in exec.chars() {
        match c {
            '"' => dentro = !dentro,
            ' ' if !dentro => trozos.push(std::mem::take(&mut actual)),
            c => actual.push(c),
        }
    }
    trozos.push(actual);
    trozos
        .into_iter()
        .find(|t| !t.is_empty() && t != "env" && t != "/usr/bin/env" && !t.contains('='))
}

/// Abre el gestor de archivos con el programa señalado.
fn ubicacion(p: &Path) -> Result<(), String> {
    let t = fs::read_to_string(p).unwrap_or_default();
    let bin = escritorio::campo(&t, "Exec")
        .and_then(|e| programa(&e))
        .and_then(|b| {
            let b = PathBuf::from(b);
            if b.is_absolute() {
                return b.is_file().then_some(b);
            }
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|d| d.join(&b))
                .find(|x| x.is_file())
        })
        // Detrás de un enlace de /usr/bin suele estar la carpeta de verdad.
        .map(|b| fs::canonicalize(&b).unwrap_or(b))
        .unwrap_or_else(|| p.to_path_buf());
    let uri = format!(
        "file://{}",
        bin.to_string_lossy()
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' =>
                    (b as char).to_string(),
                b => format!("%{b:02X}"),
            })
            .collect::<String>()
    );
    let ok = Command::new("gdbus")
        .args(["call", "--session", "--timeout", "5"])
        .args(["--dest", "org.freedesktop.FileManager1"])
        .args(["--object-path", "/org/freedesktop/FileManager1"])
        .args(["--method", "org.freedesktop.FileManager1.ShowItems"])
        .arg(format!("['{uri}']"))
        .arg("")
        .output()
        .is_ok_and(|o| o.status.success());
    if ok {
        return Ok(());
    }
    lanzar(
        "gio",
        &["open", &bin.parent().unwrap_or(&bin).to_string_lossy()],
    )
}

/// Abre el menú, o lo cierra si ya estaba. Se queda un rato en memoria para salir al instante.
fn menu() -> Result<(), String> {
    if !estilo::panel_disponible() {
        return Err("quickshell?".into());
    }
    let d = rutas::dir_datos().join("aplicaciones");
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let qml = d.join("shell.qml");
    if fs::read_to_string(&qml).ok().as_deref() != Some(QML) {
        fs::write(&qml, QML).map_err(|e| e.to_string())?;
    }
    let abierto = Command::new("quickshell")
        .args(["ipc", "-p"])
        .arg(&d)
        .args(["call", "aplicaciones", "alternar"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if abierto {
        return Ok(());
    }
    let mut c = Command::new("setsid");
    c.args(["-f", "quickshell", "-p"]).arg(&d);
    if let Some(t) = salida(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "icon-theme"],
    ) {
        c.env("QS_ICON_THEME", t.trim_matches('\''));
    }
    c.env(
        "GEA_BINARIO",
        std::env::current_exe().map_err(|e| e.to_string())?,
    )
    .env("GEA_IDIOMA", idioma::idioma_interfaz().codigo())
    .env("QS_DISABLE_CRASH_HANDLER", "1")
    .env_remove(crate::relevo::MARCA)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn orden(a: &[String]) -> Result<(), String> {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] => menu(),
        ["list"] => {
            let v = listar(&carpetas(), idioma::idioma_interfaz().codigo(), &uso());
            println!("{}", serde_json::Value::from(v));
            Ok(())
        }
        ["open", r] => {
            let p = ficha(r)?;
            cambiar(|u| *u.veces.entry(id_de(&p)).or_default() += 1)?;
            lanzar("gio", &["launch", r])
        }
        ["pin", r] => anclar(&ficha(r)?),
        ["unpin", r] => anclada(&ficha(r)?).map_or(Ok(()), |d| a_la_papelera(&d)),
        ["where", r] => ubicacion(&ficha(r)?),
        ["favorite", r] => {
            let id = id_de(&ficha(r)?);
            cambiar(|u| {
                if !u.favoritas.remove(&id) {
                    u.favoritas.insert(id);
                }
            })
        }
        ["hide", r] => {
            let id = id_de(&ficha(r)?);
            cambiar(|u| {
                u.ocultas.insert(id);
            })
        }
        ["unhide"] => cambiar(|u| u.ocultas.clear()),
        ["origin", r] => {
            println!("{}", explicar(&origen(&ficha(r)?)));
            Ok(())
        }
        ["uninstall", r] => desinstalar(&ficha(r)?),
        _ => Err(
            "gea apps [list | open | pin | unpin | where | favorite | hide | unhide | origin | uninstall] <ficha.desktop>"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desinstalar_pide_una_palabra() {
        let prueba = |escrito: &str| {
            let g = guion_quitar("echo BORRADO", "x");
            let o = Command::new("sh")
                .args([
                    "-c",
                    &format!("printf '{escrito}\\n\\n' | sh -c \"$1\""),
                    "sh",
                    &g,
                ])
                .output()
                .unwrap();
            String::from_utf8_lossy(&o.stdout).contains("BORRADO")
        };
        assert!(!prueba("") && !prueba("s") && !prueba("i"));
        assert!(prueba(dos("quitar", "remove")));
    }

    #[test]
    fn la_ficha_del_usuario_manda_y_las_ocultas_no_salen() {
        let d = std::env::temp_dir().join(format!("gea-apps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (a, b) = (d.join("a"), d.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let f = |p: PathBuf, n: &str, x: &str| {
            fs::write(
                p,
                format!("[Desktop Entry]\nType=Application\nName={n}\nExec=x\n{x}"),
            )
            .unwrap()
        };
        f(a.join("uno.desktop"), "Mia", "Categories=Game;\n");
        f(b.join("uno.desktop"), "Del sistema", "");
        f(b.join("dos.desktop"), "Dos", "");
        f(b.join("tres.desktop"), "Tres", "NoDisplay=true\n");
        f(b.join("cuatro.desktop"), "Cuatro", "");
        let u = Uso {
            veces: [("dos.desktop".to_string(), 3)].into(),
            ocultas: ["cuatro.desktop".to_string()].into(),
            ..Uso::default()
        };
        let l = listar(&[a, b], "es", &u);
        let n: Vec<&str> = l.iter().filter_map(|x| x["nombre"].as_str()).collect();
        assert_eq!(n, ["Dos", "Mia"]);
        assert_eq!(l[1]["grupo"], "juegos");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn hereda_el_orden_de_rofi() {
        let u = de_rofi("3 Bongo Cat.desktop\n1 a.desktop\nmal\n");
        assert_eq!(u.get("Bongo Cat.desktop"), Some(&3));
        assert_eq!(u.len(), 2);
    }

    #[test]
    fn sabe_quien_gestiona_cada_juego() {
        assert_eq!(
            de_enlace("steam steam://rungameid/3419430"),
            Some(Origen::Steam("3419430".into()))
        );
        assert_eq!(
            de_enlace("\"/x/Epic\" \"com.epicgames.launcher://apps/a?action=launch\""),
            Some(Origen::Epic)
        );
        assert_eq!(de_enlace("firefox %u"), None);
    }

    #[test]
    fn un_nombre_raro_no_llega_a_la_terminal() {
        assert!(nombre_seguro("lib32-gtk+") && nombre_seguro("org.gnome.Boxes"));
        assert!(
            !nombre_seguro("a; rm -rf ~") && !nombre_seguro("--root=/") && !nombre_seguro("$(x)")
        );
    }

    #[test]
    fn encuentra_el_programa_de_una_linea_exec() {
        assert_eq!(
            programa("env A=1 \"/opt/Mi App/app\" %U").as_deref(),
            Some("/opt/Mi App/app")
        );
        assert_eq!(programa("firefox %u").as_deref(), Some("firefox"));
    }
}
