//! Alarmas locales: systemd programa una única llamada al ejecutable de Gea.
//! No hay bucle de sondeo, modelo residente ni texto privado en la unidad.
use crate::{idioma::dos, rutas};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const PREFIJO: &str = "gea-robot-recordatorio-";
const MAX_SEG: u64 = 7 * 24 * 3600;
const MIN_SEG: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recordatorio {
    Crear { segundos: u64, texto: String },
    Listar,
    Cancelar(String),
    Uso,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Aviso {
    vence: u64,
    texto: String,
}

fn ahora() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|e| e.to_string())
}

fn id_valido(id: &str) -> bool {
    id.len() == 6 && id.bytes().all(|b| b.is_ascii_digit())
}

fn unidad(id: &str) -> Result<String, String> {
    if !id_valido(id) {
        return Err(dos(
            "Identificador de recordatorio no válido.",
            "Invalid reminder ID.",
        )
        .into());
    }
    Ok(format!("{PREFIJO}{id}"))
}

fn dir() -> PathBuf {
    rutas::dir_datos().join("recordatorios")
}

fn crear_dir_privado(d: &Path) -> Result<(), String> {
    if !d.exists() {
        let mut b = fs::DirBuilder::new();
        b.recursive(true).mode(0o700);
        b.create(d).map_err(|e| e.to_string())?;
    }
    let m = fs::symlink_metadata(d).map_err(|e| e.to_string())?;
    if !m.is_dir() || m.permissions().mode() & 0o077 != 0 {
        return Err(dos(
            "El directorio de recordatorios no es privado.",
            "Reminder directory is not private.",
        )
        .into());
    }
    Ok(())
}

fn texto_valido(t: &str) -> bool {
    !t.trim().is_empty() && t.chars().count() <= 240 && !t.chars().any(char::is_control)
}

fn guardar(d: &Path, id: &str, a: &Aviso) -> Result<(), String> {
    unidad(id)?;
    let f = d.join(format!("{id}.json"));
    let bytes = serde_json::to_vec(a).map_err(|e| e.to_string())?;
    let mut archivo = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&f)
        .map_err(|e| e.to_string())?;
    if let Err(e) = archivo.write_all(&bytes).and_then(|_| archivo.sync_all()) {
        let _ = fs::remove_file(f);
        return Err(e.to_string());
    }
    Ok(())
}

fn leer(d: &Path, id: &str) -> Result<Aviso, String> {
    unidad(id)?;
    let f = d.join(format!("{id}.json"));
    let m = fs::symlink_metadata(&f).map_err(|e| e.to_string())?;
    if !m.is_file() || m.len() > 4096 || m.permissions().mode() & 0o077 != 0 {
        return Err(dos(
            "Archivo de recordatorio no válido.",
            "Invalid reminder file.",
        )
        .into());
    }
    let a: Aviso = serde_json::from_slice(&fs::read(f).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if !texto_valido(&a.texto) {
        return Err(dos("Texto de recordatorio no válido.", "Invalid reminder text.").into());
    }
    Ok(a)
}

fn ids(d: &Path) -> Result<Vec<String>, String> {
    crear_dir_privado(d)?;
    let mut lista: Vec<String> = fs::read_dir(d)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let p = e.path();
            (p.extension().is_some_and(|s| s == "json"))
                .then(|| {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .filter(|s| id_valido(s))
                        .map(str::to_string)
                })
                .flatten()
        })
        .collect();
    lista.sort_unstable();
    Ok(lista)
}

fn comando(programa: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new("/usr/bin/timeout")
        .args(["6s", programa])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!(
            "{programa}: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().into())
}

fn unidades_salida(s: &str) -> Vec<String> {
    s.lines()
        .filter_map(|l| {
            let n = l
                .split_whitespace()
                .next()?
                .strip_prefix(PREFIJO)?
                .strip_suffix(".timer")?;
            id_valido(n).then(|| n.to_string())
        })
        .collect()
}

fn activos() -> Result<Vec<String>, String> {
    let p = format!("{PREFIJO}*.timer");
    let r = comando(
        "/usr/bin/systemctl",
        &[
            "--user",
            "list-units",
            "--type=timer",
            "--state=active",
            "--plain",
            "--no-legend",
            "--no-pager",
            &p,
        ],
    )?;
    Ok(unidades_salida(&r))
}

fn args_programar(
    id: &str,
    vence: u64,
    ejecutable: &Path,
    datos: &Path,
) -> Result<Vec<String>, String> {
    let u = unidad(id)?;
    if !ejecutable.is_absolute() || !datos.is_absolute() {
        return Err("Gea executable / XDG_DATA_HOME must be absolute".into());
    }
    let ejecutable = ejecutable
        .to_str()
        .filter(|s| !s.is_empty())
        .ok_or("Gea executable")?;
    let datos = datos.to_str().ok_or("XDG_DATA_HOME")?;
    Ok(vec![
        "--user".into(),
        "--no-ask-password".into(),
        "--collect".into(),
        "--expand-environment=no".into(),
        format!("--unit={u}"),
        format!("--on-calendar=@{vence}"),
        "--timer-property=AccuracySec=1s".into(),
        "--timer-property=WakeSystem=no".into(),
        "--timer-property=RemainAfterElapse=no".into(),
        format!("--setenv=XDG_DATA_HOME={datos}"),
        "--description=Recordatorio local de Gea".into(),
        "--".into(),
        ejecutable.into(),
        "robot".into(),
        "reminder-fire".into(),
        id.into(),
    ])
}

fn duracion(seg: u64) -> String {
    format!(
        "{} h {:02} min {:02} s",
        seg / 3600,
        seg / 60 % 60,
        seg % 60
    )
}

fn crear(seg: u64, texto: &str) -> Result<String, String> {
    if !(MIN_SEG..=MAX_SEG).contains(&seg) || !texto_valido(texto) {
        return Err(dos(
            "Usa entre 10 segundos y 7 días y un texto breve.",
            "Use 10 seconds to 7 days and a short message.",
        )
        .into());
    }
    // El sistema de notificaciones puede estar ausente. No prometemos avisar entonces.
    if !Path::new("/usr/bin/notify-send").is_file() {
        return Err(dos(
            "No está instalado notify-send; no puedo programar avisos visuales.",
            "notify-send is missing; visual reminders cannot be scheduled.",
        )
        .into());
    }
    let activos_antes = activos()?;
    let d = dir();
    let anteriores = ids(&d)?;
    if activos_antes.len() >= 32 || anteriores.len() >= 128 {
        return Err(dos(
            "Hay demasiados recordatorios; cancela alguno.",
            "Too many reminders; cancel one first.",
        )
        .into());
    }
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let semilla = (n.as_nanos() + u128::from(std::process::id())) % 1_000_000;
    let id = (0..100)
        .map(|i| format!("{:06}", (semilla + i) % 1_000_000))
        .find(|i| !anteriores.contains(i) && !activos_antes.contains(i))
        .ok_or("No reminder ID")?;
    let vence = ahora()?.checked_add(seg).ok_or("Reminder date overflow")?;
    let e = std::env::current_exe().map_err(|e| e.to_string())?;
    let datos = rutas::dir_datos();
    let padre = datos.parent().ok_or("XDG_DATA_HOME")?;
    let args = args_programar(&id, vence, &e, padre)?;
    guardar(
        &d,
        &id,
        &Aviso {
            vence,
            texto: texto.into(),
        },
    )?;
    let r = comando(
        "/usr/bin/systemd-run",
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    // Incluso un error de transporte puede dejar una unidad: no asumir que no se creó.
    match activos() {
        Ok(v) if v.contains(&id) => Ok(format!(
            "{} {} ({}). {}",
            dos("Recordatorio", "Reminder"),
            id,
            duracion(seg),
            dos(
                "Programado para esta sesión; puedes cancelarlo por identificador.",
                "Scheduled for this session; cancel it by ID."
            )
        )),
        Ok(_) => {
            let _ = fs::remove_file(d.join(format!("{id}.json")));
            Err(r.err().unwrap_or_else(|| {
                dos(
                    "No se pudo verificar el temporizador.",
                    "Could not verify the timer.",
                )
                .into()
            }))
        }
        Err(e) => Err(format!(
            "{} {id}. {e}",
            dos(
                "No se pudo comprobar el estado del recordatorio",
                "Could not check reminder status"
            )
        )),
    }
}

fn listar() -> Result<String, String> {
    let activos = activos()?;
    let d = dir();
    let n = ahora()?;
    let mut salida = vec![];
    for id in ids(&d)? {
        let Ok(a) = leer(&d, &id) else {
            continue;
        };
        let estado = if activos.contains(&id) {
            duracion(a.vence.saturating_sub(n))
        } else {
            dos("sin temporizador activo", "not scheduled").into()
        };
        salida.push(format!("{id} · {estado} · {}", a.texto));
    }
    if salida.is_empty() {
        return Ok(dos("No tienes recordatorios guardados.", "No saved reminders.").into());
    }
    Ok(salida.join("\n"))
}

fn cancelar(id: &str) -> Result<String, String> {
    let u = unidad(id)?;
    let d = dir();
    let _ = leer(&d, id)?; // No parar unidades que no corresponden a un aviso de Gea.
    if activos()?.iter().any(|a| a == id) {
        comando(
            "/usr/bin/systemctl",
            &["--user", "stop", &format!("{u}.timer")],
        )?;
        if activos()?.iter().any(|a| a == id) {
            return Err(dos(
                "El temporizador sigue activo.",
                "The timer is still active.",
            )
            .into());
        }
    }
    let f = d.join(format!("{id}.json"));
    if f.exists() {
        fs::remove_file(f).map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "{} {id}. {}",
        dos("Recordatorio retirado:", "Reminder removed:"),
        dos(
            "Si había vencido, el aviso puede haberse mostrado ya.",
            "If already due, the notification may have been shown."
        )
    ))
}

/// Solo lo llama el servicio del temporizador o una ejecución local explícita.
/// El texto de usuario nunca se interpreta como una orden ni se pone en ExecStart.
pub fn disparar(id: &str) -> Result<(), String> {
    let d = dir();
    crear_dir_privado(&d)?;
    let a = leer(&d, id)?;
    if ahora()? < a.vence {
        return Err(dos(
            "El recordatorio todavía no ha vencido.",
            "Reminder is not due yet.",
        )
        .into());
    }
    let t = a
        .texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    comando(
        "/usr/bin/notify-send",
        &[
            "--app-name=Gea",
            "--icon=dialog-information",
            "--",
            "Gea · Recordatorio",
            &t,
        ],
    )?;
    fs::remove_file(d.join(format!("{id}.json"))).map_err(|e| e.to_string())
}

pub fn hacer(o: &Recordatorio) -> Result<String, String> {
    match o {
        Recordatorio::Crear { segundos, texto } => crear(*segundos, texto),
        Recordatorio::Listar => listar(),
        Recordatorio::Cancelar(id) => cancelar(id),
        Recordatorio::Uso => Ok(dos("Di «recuérdame en 10 minutos beber agua», «temporizador de 5 minutos», «pomodoro», «mis recordatorios» o «cancela recordatorio 123456». Los avisos son de la sesión actual, no sobreviven a un reinicio.", "Say 'remind me in 10 minutes', 'timer 5 minutes', or list or cancel a reminder. Reminders belong to the current session.").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solo_ids_y_unidades_propias() {
        assert!(unidad("../../x").is_err());
        assert!(unidad("12345").is_err());
        assert_eq!(unidades_salida("gea-robot-recordatorio-123456.timer loaded active waiting\notro.timer loaded active waiting\ngea-robot-recordatorio-../.timer loaded active waiting"), vec!["123456"]);
    }
    #[test]
    fn la_unidad_no_contiene_texto_ni_abre_shell() {
        let v = args_programar(
            "123456",
            1798999999,
            Path::new("/usr/bin/gea"),
            Path::new("/home/demo/.local/share"),
        )
        .unwrap();
        assert_eq!(
            &v[v.len() - 4..],
            ["/usr/bin/gea", "robot", "reminder-fire", "123456"]
        );
        assert!(v.contains(&"--on-calendar=@1798999999".into()));
        assert!(v.contains(&"--timer-property=WakeSystem=no".into()));
        assert!(v.contains(&"--timer-property=RemainAfterElapse=no".into()));
        assert!(v.contains(&"--expand-environment=no".into()));
    }
    #[test]
    fn archivo_privado_y_limites() {
        let d = std::env::temp_dir().join(format!(
            "gea-reminders-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        crear_dir_privado(&d).unwrap();
        let a = Aviso {
            vence: 1,
            texto: "lee esto; no ejecutes nada".into(),
        };
        guardar(&d, "123456", &a).unwrap();
        assert_eq!(leer(&d, "123456").unwrap().texto, a.texto);
        assert!(guardar(&d, "123456", &a).is_err());
        assert_eq!(
            fs::metadata(d.join("123456.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert!(!texto_valido("salto\n"));
        assert!(!texto_valido(&"a".repeat(241)));
        fs::remove_dir_all(d).unwrap();
    }
}
