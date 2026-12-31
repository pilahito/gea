//! Vista previa real de un proyecto: lo arranca entero en un Hyprland anidado dentro de una
//! ventana, sin tocar el escritorio del usuario.
//!
//! El proyecto se copia a un HOME desechable y corre en un contenedor de `bubblewrap`: sistema en
//! solo lectura, sin red, sin el HOME real, sin discos montados y sin el bus del sistema (sus
//! botones de apagar no hacen nada). Al cerrar la ventana se borra todo.

use crate::idioma::dos;
use crate::{
    capa_personal, dependencias, fondos_perfil, hyprlang, instalar, motor, preview, rutas,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const API_HYPRLAND: &str = "/usr/share/hypr/hyprland.lua";
const CLASE_ANIDADA: &str = "aquamarine";

pub struct Vista {
    pid: u32,
    viva: Arc<AtomicBool>,
    /// Cosas que faltan o no se pudieron traducir; no impiden ver el proyecto.
    pub avisos: Vec<String>,
}

impl Vista {
    pub fn activa(&self) -> bool {
        self.viva.load(Ordering::SeqCst)
    }

    pub fn cerrar(&self) {
        if self.activa() {
            let _ = Command::new("kill").arg(self.pid.to_string()).status();
        }
    }
}

fn en_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

/// Motivo por el que no se puede abrir una vista aislada en este equipo, si lo hay.
pub fn impedimento() -> Option<String> {
    let faltan: Vec<&str> = [
        ("bwrap", "bubblewrap"),
        ("Hyprland", "hyprland"),
        ("dbus-run-session", "dbus"),
    ]
    .iter()
    .filter(|(b, _)| !en_path(b))
    .map(|(_, p)| *p)
    .collect();
    if !faltan.is_empty() {
        return Some(format!("instala: {}", faltan.join(" ")));
    }
    if !hyprlang::hyprland_usa_lua() || !Path::new(API_HYPRLAND).is_file() {
        return Some("hace falta un Hyprland con configuración Lua".into());
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Some("hace falta una sesión Wayland".into());
    }
    None
}

/// Arranca el proyecto en una ventana. `monitor` indica en qué pantalla dejarla.
pub fn abrir(repo: &Path, monitor: Option<&str>) -> Result<Vista, String> {
    if let Some(m) = impedimento() {
        return Err(m);
    }
    let base = rutas::dir_cache().join("vista").join(format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    let avisos = match preparar(repo, &base) {
        Ok(a) => a,
        Err(e) => {
            let _ = fs::remove_dir_all(&base);
            return Err(e);
        }
    };
    registrar_icono();
    let previas = ventanas_anidadas();
    let mut orden = comando(&base)?;
    let viva = Arc::new(AtomicBool::new(true));
    let (envia, recibe) = std::sync::mpsc::channel();
    let fallo = Arc::new(std::sync::Mutex::new(String::new()));
    let fallo_hilo = fallo.clone();
    let marca = viva.clone();
    // El hilo que crea el proceso debe vivir tanto como él: `--die-with-parent` lo vigila.
    std::thread::spawn(move || {
        match orden.spawn() {
            Ok(mut hijo) => {
                let _ = envia.send(Ok(hijo.id()));
                let _ = hijo.wait();
            }
            Err(e) => {
                let _ = envia.send(Err(e.to_string()));
            }
        }
        if let (Ok(t), Ok(mut f)) = (
            fs::read_to_string(base.join("registro.log")),
            fallo_hilo.lock(),
        ) {
            *f = t.lines().last().unwrap_or("").to_string();
        }
        marca.store(false, Ordering::SeqCst);
        let _ = fs::remove_dir_all(&base);
    });
    let pid = recibe
        .recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("no se pudo iniciar la vista previa: {e}"))?;
    let vista = Vista { pid, viva, avisos };
    colocar_ventana(&vista, &previas, monitor);
    if !vista.activa() {
        let detalle = fallo.lock().map(|f| f.clone()).unwrap_or_default();
        return Err(format!("la vista previa no llegó a arrancar: {detalle}"));
    }
    Ok(vista)
}

/// Ficha oculta para que docks y barras muestren el icono de Gea en la ventana de la demo y no
/// el de «imagen no encontrada».
fn registrar_icono() {
    let datos = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")));
    let Some(dir) = datos.map(|d| d.join("applications")) else {
        return;
    };
    let ficha = dir.join(format!("{CLASE_ANIDADA}.desktop"));
    if fs::symlink_metadata(&ficha).is_err() && fs::create_dir_all(&dir).is_ok() {
        let _ = fs::write(
            ficha,
            format!(
                "[Desktop Entry]\nType=Application\nName=Gea · Vista previa\nIcon=io.pilahito.Gea\nExec=gea\nNoDisplay=true\nStartupWMClass={CLASE_ANIDADA}\n"
            ),
        );
    }
}

/// Monta el HOME desechable con el proyecto y devuelve los avisos.
fn preparar(repo: &Path, base: &Path) -> Result<Vec<String>, String> {
    let home = base.join("home");
    let config = home.join(".config");
    let gea = home.join(".gea");
    fs::create_dir_all(&config).map_err(|e| e.to_string())?;
    fs::create_dir_all(&gea).map_err(|e| e.to_string())?;

    let mut avisos = Vec::new();
    let mut plan = instalar::planificar(repo, &config)?;
    if plan.pasos.is_empty() {
        let dudosas = plan.dudosas.clone();
        instalar::incluir(&mut plan, &dudosas, &config);
    }
    if plan.pasos.is_empty() {
        return Err("no hay ninguna configuración que mostrar en este proyecto".into());
    }
    instalar::aplicar(&plan, &base.join("copia"))?;

    let lua = config.join("hypr/hyprland.lua");
    if !lua.is_file() {
        fs::create_dir_all(config.join("hypr")).map_err(|e| e.to_string())?;
        fs::copy(API_HYPRLAND, &lua).map_err(|e| e.to_string())?;
        if let Some(p) = plan.plataformas.iter().find(|p| p.nombre != "Hyprland") {
            avisos.push(format!(
                "{} {}",
                p.nombre,
                dos(
                    "no es Hyprland: se muestran su barra y sus paneles sobre Hyprland.",
                    "is not Hyprland: its bar and panels are shown on top of Hyprland."
                )
            ));
        }
    }
    let mut texto = fs::read_to_string(&lua).map_err(|e| e.to_string())?;
    let sin = texto
        .split_once("-- Sin equivalente conocido")
        .map_or(0, |(_, r)| {
            r.lines().filter(|l| l.starts_with("--   ")).count()
        });
    if sin > 0 {
        avisos.push(format!(
            "{sin} {}",
            dos(
                "líneas de su configuración no tienen equivalente.",
                "lines of its configuration have no equivalent."
            )
        ));
    }
    texto.push_str(BLOQUE_DEMO);
    fs::write(&lua, texto).map_err(|e| e.to_string())?;

    // La misma capa que se pondría al aplicar: lo tuyo, botones y dock.
    let mia = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(mia) = &mia {
        avisos.extend(capa_personal::escribir(
            repo,
            &plan,
            &capa_personal::capturar_sesion(),
            &capa_personal::Destino {
                hypr: &config.join("hypr"),
                visible: &mia.join(".config/hypr"),
                anterior: Some(&mia.join(".config/hypr")),
                repo_visible: &mia.join(".gea/repo"),
                demo: true,
            },
        )?);
        // Copia de tus fichas de aplicación: iconos del dock y del menú.
        let fichas = ".local/share/applications";
        if mia.join(fichas).is_dir() {
            let _ = fs::create_dir_all(home.join(".local/share"));
            copiar_repo(&mia.join(fichas), &home.join(fichas))?;
        }
        let fijados = ".cache/nwg-dock-pinned";
        let _ = fs::create_dir_all(home.join(".cache"));
        let _ = fs::copy(mia.join(fijados), home.join(fijados));
    }
    copiar_repo(repo, &gea.join("repo"))?;
    capa_personal::traducir(&config);
    capa_personal::traducir(&gea.join("repo"));

    if let Some(f) = elegir_fondo(repo) {
        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let _ = fs::copy(&f, config.join(format!("hypr/gea-fondo.{ext}")));
    }
    let guion = gea.join("arranque.sh");
    fs::write(&guion, ARRANQUE).map_err(|e| e.to_string())?;
    fs::set_permissions(&guion, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;

    for m in &plan.motores {
        if !motor::motor_instalado(m.nombre) {
            avisos.push(format!(
                "{} {}",
                dos(
                    "Esa parte no se verá, falta:",
                    "That part will not show, missing:"
                ),
                m.nombre
            ));
        }
    }
    let deps = dependencias::analizar_repo(repo);
    if !deps.todo_listo() {
        avisos.push(
            dos(
                "Usa programas que no tienes instalados; míralo en «Componentes».",
                "It uses programs you do not have; see “Components”.",
            )
            .into(),
        );
    }
    Ok(avisos)
}

/// Copia del proyecto para sus lanzadores: así se puede traducir sin tocar el original.
fn copiar_repo(repo: &Path, destino: &Path) -> Result<(), String> {
    let ok = Command::new("cp")
        .args(["-a", "--reflink=auto", "--"])
        .arg(repo)
        .arg(destino)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err("no se pudo copiar el proyecto para la vista previa".into())
    }
}

/// Ajustes finales de la sesión de prueba (van detrás de los del proyecto).
const BLOQUE_DEMO: &str = r#"

-- Vista previa de Gea
hl.config({ ecosystem = { no_update_news = true, no_donation_nag = true } })
hl.config({ debug = { suppress_errors = true } })
hl.config({ misc = { disable_hyprland_logo = true, disable_splash_rendering = true } })
hl.monitor({ output = "WAYLAND-1", mode = "preferred", position = "0x0", scale = 1 })
hl.window_rule({ match = { class = "^(kitty|foot|Alacritty)$" }, float = true, size = "720 400", center = true })
hl.on("hyprland.start", function() hl.exec_cmd("sh ~/.gea/arranque.sh") end)
"#;

/// Una terminal de muestra, para ver bordes, botones y colores de ventana.
const ARRANQUE: &str = r#"#!/bin/sh
sleep 4
for t in kitty foot alacritty; do
  command -v $t >/dev/null 2>&1 && exec $t
done
"#;

/// Fondo para la demo: el del tema o, si no trae, el que tiene puesto el usuario.
fn elegir_fondo(repo: &Path) -> Option<PathBuf> {
    fondo_del_tema(repo).or_else(|| fondos_perfil::actuales().into_values().next())
}

/// La mejor imagen de fondo que trae el propio proyecto.
pub(crate) fn fondo_del_tema(repo: &Path) -> Option<PathBuf> {
    let mut cola = vec![(repo.to_path_buf(), 0)];
    let mut mejor: Option<(u64, PathBuf)> = None;
    while let Some((d, nivel)) = cola.pop() {
        let Ok(rd) = fs::read_dir(&d) else {
            continue;
        };
        for e in rd.filter_map(Result::ok) {
            let Ok(m) = e.metadata() else {
                continue;
            };
            let p = e.path();
            if m.is_dir() && nivel < 6 && e.file_name() != ".git" {
                cola.push((p, nivel + 1));
                continue;
            }
            let rel = p
                .strip_prefix(repo)
                .unwrap_or(&p)
                .to_string_lossy()
                .to_lowercase();
            let es_imagen = [".png", ".jpg", ".jpeg", ".webp"]
                .iter()
                .any(|x| rel.ends_with(x));
            let es_fondo = rel.contains("wall") || rel.contains("background");
            let es_captura = rel.contains("screenshot") || rel.contains("preview");
            if m.is_file()
                && es_imagen
                && es_fondo
                && !es_captura
                && m.len() < 40 * 1024 * 1024
                && mejor.as_ref().is_none_or(|(t, _)| m.len() > *t)
            {
                mejor = Some((m.len(), p));
            }
        }
    }
    mejor.map(|(_, p)| p)
}

fn comando(base: &Path) -> Result<Command, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME no está definido")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR no está definido")?;
    let pantalla = std::env::var_os("WAYLAND_DISPLAY").ok_or("sin sesión Wayland")?;
    let mut c = Command::new("bwrap");
    c.args(["--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev"])
        .args(["--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run"])
        .arg("--dir")
        .arg(&runtime)
        .args(["--chmod", "0700"])
        .arg(&runtime)
        .arg("--ro-bind")
        .arg(runtime.join(&pantalla))
        .arg(runtime.join("wayland-gea"));
    // Discos y carpetas personales, fuera (solo los que existan: `/` es de solo lectura).
    for d in ["/mnt", "/media", "/home"] {
        if Path::new(d).is_dir() {
            c.args(["--tmpfs", d]);
        }
    }
    c.arg("--bind").arg(base.join("home")).arg(&home);
    for (rel, destino) in [
        (".local/share/fonts", home.join(".local/share/fonts")),
        (".local/share/icons", home.join(".local/share/icons")),
        (".local/share/themes", home.join(".local/share/themes")),
        (".icons", home.join(".icons")),
        (".fonts", home.join(".fonts")),
        (".local/bin", PathBuf::from("/run/gea-bin")),
    ] {
        c.arg("--ro-bind-try").arg(home.join(rel)).arg(destino);
    }
    c.args(["--unshare-pid", "--unshare-net", "--unshare-ipc"])
        .args(["--die-with-parent", "--new-session", "--clearenv"]);
    let texto = |p: &Path| p.to_string_lossy().into_owned();
    let mut entorno = vec![
        ("HOME", texto(&home)),
        ("XDG_RUNTIME_DIR", texto(&runtime)),
        ("WAYLAND_DISPLAY", "wayland-gea".to_string()),
        ("XDG_SESSION_TYPE", "wayland".to_string()),
        (
            "PATH",
            format!(
                "{}:/usr/local/bin:/usr/bin:/bin:/run/gea-bin",
                texto(&home.join(".local/bin"))
            ),
        ),
    ];
    for v in ["USER", "LANG", "LC_ALL", "XCURSOR_THEME", "XCURSOR_SIZE"] {
        if let Ok(x) = std::env::var(v) {
            entorno.push((v, x));
        }
    }
    for (k, v) in entorno {
        c.args(["--setenv", k, &v]);
    }
    c.arg("--chdir").arg(&home).args(["dbus-run-session", "--"]);
    c.arg(if en_path("start-hyprland") {
        "start-hyprland"
    } else {
        "Hyprland"
    });
    let registro = fs::File::create(base.join("registro.log")).map_err(|e| e.to_string())?;
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(registro);
    Ok(c)
}

/// Direcciones de las sesiones anidadas abiertas en el escritorio del usuario.
fn ventanas_anidadas() -> Vec<String> {
    preview::hyprland_enviar("j/clients")
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .unwrap_or_default()
        .iter()
        .filter(|v| v["class"] == CLASE_ANIDADA)
        .filter_map(|v| v["address"].as_str().map(str::to_string))
        .collect()
}

/// Tamaño de la vista: 16:9 y unas cuatro quintas partes de la pantalla (la indicada o, si no,
/// la que se está usando).
fn tamano_vista(monitores: &serde_json::Value, monitor: Option<&str>) -> (i64, i64) {
    let elegido = monitores.as_array().and_then(|l| {
        l.iter().find(|m| match monitor {
            Some(n) => m["name"] == n,
            None => m["focused"] == true,
        })
    });
    let Some(m) = elegido else {
        return (1600, 900);
    };
    let escala = m["scale"].as_f64().filter(|e| *e > 0.0).unwrap_or(1.0);
    let lado = |c: &str| m[c].as_f64().unwrap_or(0.0) / escala;
    let (mut ancho, mut alto) = (lado("width"), lado("height"));
    if m["transform"].as_i64().unwrap_or(0) % 2 == 1 {
        std::mem::swap(&mut ancho, &mut alto);
    }
    let x = (ancho * 0.83).min(alto * 0.83 * 16.0 / 9.0);
    if x < 640.0 {
        return (1600, 900);
    }
    (x as i64, (x * 9.0 / 16.0) as i64)
}

/// Espera a la ventana y, si el escritorio es Hyprland, la deja flotando a buen tamaño.
fn colocar_ventana(vista: &Vista, previas: &[String], monitor: Option<&str>) {
    if preview::ruta_socket_hyprland().is_none() {
        std::thread::sleep(Duration::from_millis(1500));
        return;
    }
    let monitores = preview::hyprland_enviar("j/monitors")
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let (ancho, alto) = tamano_vista(&monitores, monitor);
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(200));
        if !vista.activa() {
            return;
        }
        let Some(dir) = ventanas_anidadas()
            .into_iter()
            .find(|d| !previas.contains(d))
        else {
            continue;
        };
        let w = format!("window = \"address:{dir}\"");
        let mut ordenes = Vec::new();
        if let Some(m) = monitor {
            ordenes.push(format!(
                "hl.dsp.window.move({{ monitor = {}, follow = false, {w} }})",
                hyprlang::cadena(m)
            ));
        }
        ordenes.push(format!(
            "hl.dsp.window.float({{ action = \"enable\", {w} }})"
        ));
        ordenes.push(format!(
            "hl.dsp.window.resize({{ x = {ancho}, y = {alto}, {w} }})"
        ));
        ordenes.push(format!("hl.dsp.window.center({{ {w} }})"));
        for o in ordenes {
            let _ = preview::hyprland_enviar(&format!("dispatch {o}"));
        }
        return;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_vista_se_ajusta_a_la_pantalla() {
        let m = serde_json::json!([
            {"name":"A","width":1920,"height":1080,"scale":1.0,"transform":0,"focused":true},
            {"name":"B","width":2560,"height":1440,"scale":1.0,"transform":0,"focused":false},
            {"name":"V","width":1920,"height":1080,"scale":1.0,"transform":1,"focused":false}
        ]);
        assert_eq!(tamano_vista(&m, None), (1593, 896));
        assert_eq!(tamano_vista(&m, Some("B")), (2124, 1195));
        assert_eq!(tamano_vista(&m, Some("V")), (896, 504));
        assert_eq!(tamano_vista(&m, Some("Z")), (1600, 900));
    }

    #[test]
    fn prepara_un_home_con_conf_traducido_y_shell() {
        if !hyprlang::hyprland_usa_lua() {
            return; // Sin Hyprland instalado no hay vista aislada (ver `impedimento`).
        }
        let d = std::env::temp_dir().join(format!("gea-vista-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let repo = d.join("repo");
        fs::create_dir_all(repo.join(".config/hypr/conf")).unwrap();
        fs::create_dir_all(repo.join(".config/waybar")).unwrap();
        fs::write(repo.join(".config/waybar/style.css"), "").unwrap();
        fs::write(
            repo.join(".config/hypr/hyprland.conf"),
            "source = ~/.config/hypr/conf/a.conf\n",
        )
        .unwrap();
        fs::write(
            repo.join(".config/hypr/conf/a.conf"),
            "exec-once = waybar\n",
        )
        .unwrap();
        let base = d.join("base");
        preparar(&repo, &base).unwrap();
        let lua = fs::read_to_string(base.join("home/.config/hypr/hyprland.lua")).unwrap();
        assert!(lua.contains("hl.exec_cmd(\"waybar\")"), "{lua}");
        assert!(lua.contains("arranque.sh"));
        assert!(base.join("home/.config/waybar/style.css").is_file());
        assert!(!repo.join(".config/hypr/hyprland.lua").exists());
        let _ = fs::remove_dir_all(&d);
    }
}
