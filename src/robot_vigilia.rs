//! Vigilia temporal propia de Gea. No modifica la configuración de energía,
//! no desactiva el bloqueo de pantalla y no toca inhibidores ajenos.
use crate::idioma::dos;
use std::process::Command;
use std::time::Duration;

const UNIDAD: &str = "gea-robot-vigilia.service";
const QUIEN: &str = "Gea-Robot";
const LIMITE: &str = "3600";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vigilia {
    Activar,
    Desactivar,
    Estado,
}

fn comando(programa: &str, argumentos: &[&str]) -> Result<String, String> {
    let o = Command::new("/usr/bin/timeout")
        .args(["6s", programa])
        .args(argumentos)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!(
            "{programa}: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn pid() -> Result<u64, String> {
    let unidades = comando(
        "/usr/bin/systemctl",
        &[
            "--user",
            "list-units",
            "--all",
            "--plain",
            "--no-legend",
            "--no-pager",
            UNIDAD,
        ],
    )?;
    if !unidades
        .lines()
        .any(|l| l.split_whitespace().next() == Some(UNIDAD))
    {
        return Ok(0);
    }
    comando(
        "/usr/bin/systemctl",
        &["--user", "show", "--property=MainPID", "--value", UNIDAD],
    )?
    .parse::<u64>()
    .map_err(|e| e.to_string())
}

// ListInhibitors returns a(ssssuu): what, who, why, mode, uid, pid.
fn tiene_inhibidor(json: &str, pid: u64) -> Result<bool, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if v["type"] != "a(ssssuu)" {
        return Err("ListInhibitors: formato inesperado".into());
    }
    let filas = v["data"]
        .get(0)
        .and_then(|v| v.as_array())
        .ok_or("ListInhibitors: sin datos")?;
    if filas
        .iter()
        .any(|f| f.as_array().is_none_or(|a| a.len() != 6))
    {
        return Err("ListInhibitors: fila inesperada".into());
    }
    Ok(pid != 0
        && filas.iter().any(|f| {
            f[0].as_str()
                .is_some_and(|s| s.split(':').any(|w| w == "sleep"))
                && f[1] == QUIEN
                && f[3] == "block"
                && f[5].as_u64() == Some(pid)
        }))
}

fn activo() -> Result<bool, String> {
    let p = pid()?;
    if p == 0 {
        return Ok(false);
    }
    let json = comando(
        "/usr/bin/busctl",
        &[
            "--system",
            "--json=short",
            "call",
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "ListInhibitors",
        ],
    )?;
    tiene_inhibidor(&json, p)
}

pub fn hacer(orden: Vigilia) -> Result<String, String> {
    let apagar = || comando("/usr/bin/systemctl", &["--user", "stop", UNIDAD]);
    match orden {
        Vigilia::Estado => Ok(if activo()? {
            dos(
                "La vigilia temporal de Gea está activa. El bloqueo de pantalla no se ha cambiado.",
                "Gea's temporary sleep inhibitor is active. Screen locking is unchanged.",
            )
        } else {
            dos(
                "Gea no está impidiendo la suspensión. Otros programas o ajustes pueden hacerlo.",
                "Gea is not inhibiting sleep. Other programs or settings may be doing so.",
            )
        }
        .into()),
        Vigilia::Desactivar => {
            if activo()? {
                apagar()?;
                if activo()? {
                    return Err(
                        dos("La vigilia sigue activa.", "The inhibitor is still active.").into(),
                    );
                }
            }
            Ok(dos(
                "Gea ya no impide la suspensión. No he cambiado tu perfil de energía.",
                "Gea no longer inhibits sleep. Your power profile is unchanged.",
            )
            .into())
        }
        Vigilia::Activar => {
            if activo()? {
                return Ok(dos(
                    "La vigilia de Gea ya está activa; no he ampliado el plazo.",
                    "Gea's sleep inhibitor is already active; I haven't extended it.",
                )
                .into());
            }
            comando(
                "/usr/bin/systemd-run",
                &[
                    "--user",
                    "--no-ask-password",
                    "--collect",
                    "--unit=gea-robot-vigilia.service",
                    "--property=Type=exec",
                    "--property=RuntimeMaxSec=3600s",
                    "--property=KillMode=control-group",
                    "--",
                    "/usr/bin/systemd-inhibit",
                    "--no-ask-password",
                    "--what=sleep",
                    "--mode=block",
                    "--who=Gea-Robot",
                    "--why=Vigilia temporal solicitada",
                    "/usr/bin/sleep",
                    LIMITE,
                ],
            )?;
            // Type=exec confirms the process started, not that logind granted the lock.
            for _ in 0..10 {
                let verificado = match activo() {
                    Ok(v) => v,
                    Err(_) => break,
                };
                if verificado {
                    return Ok(dos("He impedido temporalmente la suspensión durante una hora. No he cambiado el bloqueo de pantalla ni el perfil de energía. Di «vuelve a activar la suspensión» para terminar antes.",
                                  "Sleep is inhibited for one hour. Screen lock and power profile are unchanged. Say 'resume sleep' to stop earlier.").into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            // Only stop the transient unit we just started successfully.
            let _ = apagar();
            Err(dos(
                "No he podido verificar el inhibidor de suspensión; no lo doy por activo.",
                "I could not verify the sleep inhibitor; I cannot report it as active.",
            )
            .into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifica_identidad_y_modo_del_inhibidor() {
        let j = r#"{"type":"a(ssssuu)","data":[[["sleep","Gea-Robot","test","block",1000,123],["sleep","Otro","test","block",1000,456]]]}"#;
        assert!(tiene_inhibidor(j, 123).unwrap());
        assert!(!tiene_inhibidor(j, 456).unwrap());
        assert!(!tiene_inhibidor(j, 0).unwrap());
        assert!(!tiene_inhibidor(&j.replace("block", "delay"), 123).unwrap());
        assert!(!tiene_inhibidor(&j.replace("sleep", "idle"), 123).unwrap());
        assert!(tiene_inhibidor("{}", 123).is_err());
    }
}
