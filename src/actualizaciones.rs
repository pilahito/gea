//! Tras actualizar el sistema, los complementos de Hyprland dejan de cargar hasta que se
//! recompilan. Gea lo mira al entrar en la sesión y ofrece arreglarlo, en vez de dejar al usuario
//! sin botones de ventana y con avisos de error.

use crate::{idioma::dos, preview, rutas};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Valor de `clave = '…'` en los archivos de estado de hyprpm.
fn valor<'a>(toml: &'a str, clave: &str) -> Option<&'a str> {
    toml.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == clave)
        .map(|(_, v)| v.trim().trim_matches(['\'', '"']))
}

fn cache_hyprpm() -> Option<PathBuf> {
    Some(Path::new("/var/cache/hyprpm").join(std::env::var_os("USER")?))
}

/// ¿Hay algún complemento activado en hyprpm?
fn hay_complementos(cache: &Path) -> bool {
    fs::read_dir(cache).is_ok_and(|rd| {
        rd.filter_map(Result::ok)
            .filter_map(|e| fs::read_to_string(e.path().join("state.toml")).ok())
            .any(|t| valor_algun_activo(&t))
    })
}

fn valor_algun_activo(toml: &str) -> bool {
    toml.lines()
        .filter_map(|l| l.split_once('='))
        .any(|(k, v)| k.trim() == "enabled" && v.trim() == "true")
}

/// Versión de Hyprland en marcha, tal como la compara hyprpm.
fn abi() -> Option<String> {
    let v: serde_json::Value =
        serde_json::from_str(&preview::hyprland_enviar("j/version").ok()?).ok()?;
    v["abiHash"].as_str().map(str::to_string)
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Estado {
    SinComplementos,
    AlDia,
    Desfasados,
}

fn comparar(activos: bool, compilados: Option<&str>, actual: Option<&str>) -> Estado {
    match (activos, compilados, actual) {
        (false, ..) => Estado::SinComplementos,
        (true, Some(c), Some(a)) if c != a => Estado::Desfasados,
        (true, None, Some(_)) => Estado::Desfasados,
        _ => Estado::AlDia,
    }
}

pub fn estado() -> Estado {
    let Some(cache) = cache_hyprpm() else {
        return Estado::SinComplementos;
    };
    let global = fs::read_to_string(cache.join("state.toml")).unwrap_or_default();
    comparar(
        hay_complementos(&cache),
        valor(&global, "hash"),
        abi().as_deref(),
    )
}

/// Pregunta en una ventana pequeña. `true` si se pulsa el primer botón.
fn preguntar(titulo: &str, texto: &str, si: &str, no: &str) -> bool {
    Command::new("hyprland-dialog")
        .args(["--title", "Gea", "--apptitle", titulo, "--text", texto])
        .args(["--buttons", &format!("{si};{no}")])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_or_else(
            |_| {
                // Sin el diálogo de Hyprland, al menos un aviso que se entienda.
                let _ = preview::hyprland_enviar(&format!(
                    "notify 1 15000 0 {titulo} gea updates repair"
                ));
                false
            },
            |o| String::from_utf8_lossy(&o.stdout).trim() == si,
        )
}

fn en_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

/// Recompila en una terminal: hyprpm necesita la contraseña, y solo la escribe el usuario.
pub fn reparar() -> Result<(), String> {
    let guion = format!(
        "echo '{}'; echo '{}'; echo; if hyprpm update && hyprpm reload; then echo; echo '{}'; else echo; echo '{}'; fi; read -r _",
        dos("Recompilar los complementos para tu Hyprland.", "Rebuilding the plugins for your Hyprland."),
        dos("Escribe tu contraseña si la pide (no se ve al teclear).", "Type your password if asked (it stays hidden)."),
        dos("Listo. Pulsa Intro para cerrar.", "Done. Press Enter to close."),
        dos("No se ha podido. Copia este texto para pedir ayuda y pulsa Intro.", "It failed. Copy this text to ask for help, then press Enter."),
    );
    en_terminal(&guion)
}

/// Abre una terminal con una orden que necesita la contraseña del usuario.
pub fn en_terminal(guion: &str) -> Result<(), String> {
    let terminal = ["kitty", "ghostty", "alacritty", "foot", "konsole", "xterm"]
        .into_iter()
        .find(|t| en_path(t))
        .ok_or(dos(
            "No encuentro ninguna terminal.",
            "I can't find a terminal.",
        ))?;
    Command::new("setsid")
        .args(["-f", terminal, "-e", "sh", "-c", guion])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Orden que actualiza esta distribución, sin confirmar nada por el usuario.
fn orden_sistema() -> Option<&'static str> {
    [
        ("paru", "paru -Syu"),
        ("yay", "yay -Syu"),
        ("pacman", "sudo pacman -Syu"),
        ("dnf", "sudo dnf upgrade"),
        ("zypper", "sudo zypper dup"),
        ("apt", "sudo apt update && sudo apt full-upgrade"),
    ]
    .into_iter()
    .find(|(b, _)| en_path(b))
    .map(|(_, o)| o)
}

/// Actualiza el sistema en una terminal: el usuario ve los cambios, acepta y pone su contraseña.
pub fn sistema() -> Result<(), String> {
    let orden = orden_sistema().ok_or(dos(
        "No sé actualizar esta distribución.",
        "I can't update this distribution.",
    ))?;
    en_terminal(&format!(
        "echo '{}'; echo; if {orden}; then echo; echo '{}'; else echo; echo '{}'; fi; read -r _",
        dos(
            "Actualizar el sistema. Revisa la lista y acepta tú.",
            "System update. Check the list and accept it yourself."
        ),
        dos(
            "Listo. Si ha cambiado Hyprland o el kernel, reinicia el PC. Pulsa Intro para cerrar.",
            "Done. If Hyprland or the kernel changed, restart the PC. Press Enter to close."
        ),
        dos(
            "No ha terminado. Pulsa Intro para cerrar.",
            "It did not finish. Press Enter to close."
        ),
    ))
}

fn ruta_version() -> PathBuf {
    rutas::dir_config().join("version-hyprland")
}

/// Al entrar en la sesión: carga los complementos o, si se han quedado atrás, ofrece arreglarlos.
pub fn al_entrar() -> Result<(), String> {
    match estado() {
        Estado::SinComplementos => {}
        Estado::AlDia => {
            let _ = Command::new("hyprpm")
                .arg("reload")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        Estado::Desfasados => {
            if preguntar(
                dos(
                    "Hyprland se ha actualizado",
                    "Hyprland has been updated",
                ),
                dos(
                    "Los botones de las ventanas y otros complementos hay que prepararlos para la versión nueva. Tarda un minuto y pide tu contraseña.",
                    "Window buttons and other plugins must be rebuilt for the new version. It takes a minute and asks for your password.",
                ),
                dos("Reparar ahora", "Repair now"),
                dos("Luego", "Later"),
            ) {
                reparar()?;
            }
        }
    }
    // Una versión nueva también puede dejar de entender algo de la configuración.
    let Some(actual) = abi() else { return Ok(()) };
    let anterior = fs::read_to_string(ruta_version()).unwrap_or_default();
    if anterior.trim() != actual {
        let errores = preview::hyprland_enviar("configerrors").unwrap_or_default();
        let errores = errores.trim();
        if !anterior.is_empty() && !errores.is_empty() {
            let corto: String = errores.chars().take(400).collect();
            if preguntar(
                dos(
                    "La versión nueva no entiende parte de tu configuración",
                    "The new version rejects part of your configuration",
                ),
                &corto,
                dos("Abrir Gea", "Open Gea"),
                dos("Luego", "Later"),
            ) {
                let gea = std::env::current_exe().map_err(|e| e.to_string())?;
                let _ = Command::new("setsid").arg("-f").arg(gea).status();
            }
        }
        fs::create_dir_all(rutas::dir_config()).map_err(|e| e.to_string())?;
        fs::write(ruta_version(), &actual).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Avisa de una versión nueva de Gea y la pone si se acepta.
fn version_de_gea() -> Result<(), String> {
    let Some(v) = crate::actualizar::novedad_del_dia() else {
        return Ok(());
    };
    if !preguntar(
        &format!("{} {v}", dos("Hay una Gea nueva:", "New Gea version:")),
        dos(
            "Se descarga de GitHub, se comprueba y se guarda la que tienes por si quieres volver.",
            "It is downloaded from GitHub and verified, and your current one is kept in case you want to go back.",
        ),
        dos("Actualizar", "Update"),
        dos("Luego", "Later"),
    ) {
        return Ok(());
    }
    crate::actualizar::orden(&["install".to_string()])
}

pub fn orden(a: &[String]) -> Result<(), String> {
    match a.first().map(String::as_str) {
        Some("start") => al_entrar().and(version_de_gea()),
        Some("repair" | "reparar") => reparar(),
        Some("system" | "sistema") => sistema(),
        None | Some("status" | "estado") => {
            println!(
                "{}",
                match estado() {
                    Estado::SinComplementos => dos("No usas complementos.", "No plugins in use."),
                    Estado::AlDia => dos("Todo al día.", "Everything is up to date."),
                    Estado::Desfasados => dos(
                        "Hay que recompilar los complementos: gea updates repair",
                        "Plugins need rebuilding: gea updates repair"
                    ),
                }
            );
            Ok(())
        }
        _ => Err("gea updates [status|repair|system|start]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_los_complementos_de_otra_version() {
        let t = "[state]\ndont_warn_install = true\nhash = 'abc_aq_0.16'";
        assert_eq!(valor(t, "hash"), Some("abc_aq_0.16"));
        assert_eq!(
            comparar(true, valor(t, "hash"), Some("abc_aq_0.16")),
            Estado::AlDia
        );
        assert_eq!(
            comparar(true, valor(t, "hash"), Some("def")),
            Estado::Desfasados
        );
        assert_eq!(comparar(true, None, Some("def")), Estado::Desfasados);
        // Sin poder preguntar a Hyprland no se molesta al usuario.
        assert_eq!(comparar(true, Some("abc"), None), Estado::AlDia);
        assert_eq!(
            comparar(false, Some("a"), Some("b")),
            Estado::SinComplementos
        );
    }

    #[test]
    fn solo_cuentan_los_activados() {
        assert!(valor_algun_activo(
            "[hyprbars]\nenabled = true\nfailed = false"
        ));
        assert!(!valor_algun_activo(
            "[hyprbars]\nenabled = false\nfailed = true"
        ));
    }
}
