//! Auto-rollback con proceso guardián desacoplado y rescate rápido para TTY (`gea panic`).
//!
//! Guarda el estado pendiente en `~/.local/share/gea/pending.json`. Si la ventana GTK4 o la
//! sesión fallan y nadie confirma el cambio antes de que venza el temporizador, el guardián
//! restaura la copia validando su manifiesto SHA-256 y recarga el compositor si responde.

use crate::{biblioteca, instalar, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SEGUNDOS_POR_DEFECTO: u64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pendiente {
    pub copia_id: String,
    pub plataforma: String,
    pub destino: String,
    pub expira_unix: u64,
    #[serde(default)]
    pub servicios_detenidos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoWatchdog {
    Confirmado,
    Revertido(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoRescate {
    pub copia_id: String,
    pub origen_pendiente: bool,
    pub destino: PathBuf,
    pub aviso_recarga: Option<String>,
}

/// Valida que un `copia_id` sea un único nombre seguro sin path traversal.
pub fn copia_id_seguro(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains(['/', '\\', '\0', '\n', '\r'])
        && !id.starts_with('.')
}

pub fn ahora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn ruta_pending() -> PathBuf {
    rutas::ruta_pending()
}

pub fn dir_copias() -> PathBuf {
    rutas::dir_datos().join("copias")
}

fn dir_config_usuario() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty() && Path::new(v).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

fn es_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn leer_pendiente(ruta: &Path) -> Result<Option<Pendiente>, String> {
    if !fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file()) {
        if es_symlink(ruta) {
            return Err(format!(
                "pending.json es un enlace simbólico no permitido: {}",
                ruta.display()
            ));
        }
        return Ok(None);
    }
    let texto =
        fs::read_to_string(ruta).map_err(|e| format!("no se pudo leer pending.json: {e}"))?;
    let p: Pendiente =
        serde_json::from_str(&texto).map_err(|e| format!("pending.json ilegible: {e}"))?;
    if !copia_id_seguro(&p.copia_id) {
        return Err(format!(
            "copia_id no seguro en pending.json: {}",
            p.copia_id
        ));
    }
    if p.destino.is_empty() || !Path::new(&p.destino).is_absolute() {
        return Err(format!("destino inválido en pending.json: {}", p.destino));
    }
    Ok(Some(p))
}

fn eliminar_pendiente(ruta: &Path) {
    if fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file()) {
        let _ = fs::remove_file(ruta);
    }
}

/// Intenta recargar el compositor sin abortar si falla o no está instalado.
pub fn recargar_compositor(plataforma: &str) -> Option<String> {
    let p = plataforma.to_ascii_lowercase();
    let (programa, args): (&str, &[&str]) = if p.contains("hypr") {
        ("hyprctl", &["reload"])
    } else if p.contains("sway") {
        ("swaymsg", &["reload"])
    } else if p.contains("niri") {
        ("niri", &["msg", "action", "load-config-file"])
    } else if p.contains("i3") {
        ("i3-msg", &["reload"])
    } else {
        return Some(format!(
            "sin comando de recarga conocido para '{plataforma}'"
        ));
    };

    match Command::new(programa)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(out) if out.status.success() => None,
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Some(if err.is_empty() {
                format!("{programa} salió con código {:?}", out.status.code())
            } else {
                format!("{programa}: {err}")
            })
        }
        Err(e) => Some(format!("no se pudo ejecutar {programa}: {e}")),
    }
}

fn existe_binario(nombre: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(nombre).is_file())
}

/// Lanza el proceso guardián desacoplado sin `unsafe`:
/// - Si `setsid` está disponible en `PATH`, lo usa para crear una nueva sesión completa.
/// - Además aplica `process_group(0)` y redirige stdin/stdout/stderr a `/dev/null` para que el
///   guardián sobreviva si la ventana GTK4 se cierra o cae.
fn lanzar_watchdog(exe: &Path, copia_id: &str, segundos: u64) -> Result<(), String> {
    let mut cmd = if existe_binario("setsid") {
        let mut c = Command::new("setsid");
        c.arg(exe);
        c
    } else {
        Command::new(exe)
    };
    cmd.args(["--watchdog", copia_id, "--segundos", &segundos.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("no se pudo lanzar el proceso guardián: {e}"))
}

/// Escribe `pending.json`, recarga el compositor de forma tolerante y lanza el guardián desacoplado.
pub fn iniciar_transaccion(
    copia_id: &str,
    plataforma: &str,
    destino: &Path,
    segundos: u64,
) -> Result<(Pendiente, Option<String>), String> {
    iniciar_transaccion_con_servicios(copia_id, plataforma, destino, segundos, &[])
}

/// Variante de `iniciar_transaccion` que guarda la lista de servicios detenidos para relanzarlos
/// en caso de auto-rollback o rescate con `gea panic`.
pub fn iniciar_transaccion_con_servicios(
    copia_id: &str,
    plataforma: &str,
    destino: &Path,
    segundos: u64,
    servicios_detenidos: &[String],
) -> Result<(Pendiente, Option<String>), String> {
    let segs = if segundos == 0 {
        SEGUNDOS_POR_DEFECTO
    } else {
        segundos
    };
    let pendiente = escribir_pendiente_con_servicios_en(
        &ruta_pending(),
        copia_id,
        plataforma,
        destino,
        ahora_unix(),
        segs,
        servicios_detenidos,
    )?;
    let aviso_recarga = recargar_compositor(plataforma);
    let exe = std::env::current_exe()
        .map_err(|e| format!("no se pudo resolver el binario actual: {e}"))?;
    if let Err(e) = lanzar_watchdog(&exe, copia_id, segs) {
        eliminar_pendiente(&ruta_pending());
        return Err(e);
    }
    Ok((pendiente, aviso_recarga))
}

#[cfg(test)]
fn escribir_pendiente_en(
    ruta: &Path,
    copia_id: &str,
    plataforma: &str,
    destino: &Path,
    ahora: u64,
    segundos: u64,
) -> Result<Pendiente, String> {
    escribir_pendiente_con_servicios_en(ruta, copia_id, plataforma, destino, ahora, segundos, &[])
}

fn escribir_pendiente_con_servicios_en(
    ruta: &Path,
    copia_id: &str,
    plataforma: &str,
    destino: &Path,
    ahora: u64,
    segundos: u64,
    servicios_detenidos: &[String],
) -> Result<Pendiente, String> {
    if !copia_id_seguro(copia_id) {
        return Err(format!("copia_id no seguro: {copia_id}"));
    }
    if !destino.is_absolute() {
        return Err(format!("destino debe ser absoluto: {}", destino.display()));
    }
    if es_symlink(ruta) {
        return Err("pending.json no puede ser un enlace simbólico".into());
    }
    let p = Pendiente {
        copia_id: copia_id.to_string(),
        plataforma: plataforma.to_string(),
        destino: destino.to_string_lossy().into_owned(),
        expira_unix: ahora.saturating_add(segundos),
        servicios_detenidos: servicios_detenidos.to_vec(),
    };
    biblioteca::guardar_json(ruta, &p)?;
    Ok(p)
}

/// Extiende el plazo de `pending.json` para que el guardián espere `extra_segundos` adicionales.
pub fn extender_pendiente(copia_id: &str, extra_segundos: u64) -> Result<Pendiente, String> {
    extender_pendiente_en(&ruta_pending(), copia_id, ahora_unix(), extra_segundos)
}

pub fn extender_pendiente_en(
    ruta: &Path,
    copia_id: &str,
    ahora: u64,
    extra_segundos: u64,
) -> Result<Pendiente, String> {
    if !copia_id_seguro(copia_id) {
        return Err(format!("copia_id no seguro: {copia_id}"));
    }
    if es_symlink(ruta) {
        return Err("pending.json no puede ser un enlace simbólico".into());
    }
    let Some(mut pend) = leer_pendiente(ruta)? else {
        return Err("no hay ninguna transacción pendiente que extender".into());
    };
    if pend.copia_id != copia_id {
        return Err("la transacción pendiente no coincide con esta demo".into());
    }
    let base = pend.expira_unix.max(ahora);
    pend.expira_unix = base.saturating_add(extra_segundos.clamp(5, 300));
    biblioteca::guardar_json(ruta, &pend)?;
    Ok(pend)
}

/// Confirma el cambio activo eliminando `pending.json` para cancelar el auto-rollback.
pub fn confirmar_cambio() -> Result<(), String> {
    confirmar_cambio_en(&ruta_pending())
}

pub fn confirmar_cambio_en(ruta: &Path) -> Result<(), String> {
    if es_symlink(ruta) {
        return Err("pending.json no puede ser un enlace simbólico".into());
    }
    if ruta.exists() {
        fs::remove_file(ruta).map_err(|e| format!("no se pudo borrar pending.json: {e}"))?;
    }
    Ok(())
}

/// Evalúa un único paso del guardián; devuelve `Some(estado)` cuando debe finalizar.
pub fn evaluar_watchdog_en(
    ruta: &Path,
    copias: &Path,
    copia_id: &str,
    ahora: u64,
    recargar: bool,
) -> Result<Option<EstadoWatchdog>, String> {
    if !copia_id_seguro(copia_id) {
        return Err(format!("copia_id no seguro: {copia_id}"));
    }
    let Some(pend) = leer_pendiente(ruta)? else {
        return Ok(Some(EstadoWatchdog::Confirmado));
    };
    if pend.copia_id != copia_id {
        return Ok(Some(EstadoWatchdog::Confirmado));
    }
    if ahora < pend.expira_unix {
        return Ok(None);
    }
    let copia = copias.join(&pend.copia_id);
    let destino = instalar::destino_copia(&copia).unwrap_or_else(|| PathBuf::from(&pend.destino));
    instalar::deshacer(&copia, &destino)?;
    if recargar {
        crate::fondos_perfil::restaurar_previos(&copia);
        let _ = recargar_compositor(&pend.plataforma);
        if !pend.servicios_detenidos.is_empty() {
            let _ = crate::servicios::relanzar_servicios(&pend.servicios_detenidos);
        }
    }
    eliminar_pendiente(ruta);
    Ok(Some(EstadoWatchdog::Revertido(pend.copia_id)))
}

/// Ejecuta el bucle del guardián comprobando `pending.json` cada segundo hasta confirmar o vencer.
pub fn ejecutar_watchdog(copia_id: &str, segundos: u64) -> Result<EstadoWatchdog, String> {
    if !copia_id_seguro(copia_id) {
        return Err(format!("copia_id no seguro: {copia_id}"));
    }
    let ruta = ruta_pending();
    let copias = dir_copias();
    // Límite defensivo adicional por si pending.json tiene una fecha corrupta muy lejana.
    let tope_bucle = ahora_unix()
        .saturating_add(segundos.max(1))
        .saturating_add(5);
    loop {
        let ahora = ahora_unix();
        if let Some(estado) = evaluar_watchdog_en(&ruta, &copias, copia_id, ahora, true)? {
            return Ok(estado);
        }
        if ahora >= tope_bucle {
            return Ok(EstadoWatchdog::Confirmado);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn buscar_copia_mas_reciente(copias: &Path) -> Result<Option<(String, PathBuf)>, String> {
    if !copias.exists() {
        return Ok(None);
    }
    if es_symlink(copias) {
        return Err("el directorio de copias no puede ser un enlace simbólico".into());
    }
    let mut candidatas = Vec::new();
    for e in fs::read_dir(copias).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let nombre = e.file_name().to_string_lossy().into_owned();
        if !copia_id_seguro(&nombre) || !instalar::es_copia_valida(&p) {
            continue;
        }
        let modificado = meta.modified().unwrap_or(UNIX_EPOCH);
        candidatas.push((modificado, nombre, p));
    }
    candidatas.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    Ok(candidatas.into_iter().next().map(|(_, n, p)| (n, p)))
}

/// Restaura inmediatamente la copia pendiente en `pending.json` o, si no existe, la copia válida
/// más reciente en `copias/`.
pub fn revertir_ahora_en(
    ruta: &Path,
    copias: &Path,
    destino_respaldo: &Path,
    recargar: bool,
) -> Result<ResultadoRescate, String> {
    if let Some(pend) = leer_pendiente(ruta)? {
        let copia = copias.join(&pend.copia_id);
        let destino =
            instalar::destino_copia(&copia).unwrap_or_else(|| PathBuf::from(&pend.destino));
        instalar::deshacer(&copia, &destino)?;
        eliminar_pendiente(ruta);
        let aviso_recarga = if recargar {
            crate::fondos_perfil::restaurar_previos(&copia);
            let av = recargar_compositor(&pend.plataforma);
            if !pend.servicios_detenidos.is_empty() {
                let _ = crate::servicios::relanzar_servicios(&pend.servicios_detenidos);
            }
            av
        } else {
            None
        };
        return Ok(ResultadoRescate {
            copia_id: pend.copia_id,
            origen_pendiente: true,
            destino,
            aviso_recarga,
        });
    }

    let Some((id, copia)) = buscar_copia_mas_reciente(copias)? else {
        return Err("no hay ningún cambio pendiente ni copias válidas para restaurar".into());
    };
    let destino = instalar::destino_copia(&copia).unwrap_or_else(|| destino_respaldo.to_path_buf());
    instalar::deshacer(&copia, &destino)?;
    let aviso_recarga = if recargar {
        crate::fondos_perfil::restaurar_previos(&copia);
        crate::hardware::detectar_compositor(&destino).and_then(|c| {
            let nombre = match c {
                crate::hardware::CompositorHardware::HyprlandConf
                | crate::hardware::CompositorHardware::HyprlandLua => "Hyprland",
                crate::hardware::CompositorHardware::Sway => "Sway",
                crate::hardware::CompositorHardware::Niri => "Niri",
                crate::hardware::CompositorHardware::Otro(ref o) => o.as_str(),
            };
            recargar_compositor(nombre)
        })
    } else {
        None
    };
    Ok(ResultadoRescate {
        copia_id: id,
        origen_pendiente: false,
        destino,
        aviso_recarga,
    })
}

/// Punto de entrada para `gea panic` desde TTY (sin display).
pub fn revertir_ahora() -> Result<ResultadoRescate, String> {
    revertir_ahora_en(&ruta_pending(), &dir_copias(), &dir_config_usuario(), true)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-rb-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn instalar_fixture(
        base: &Path,
        id: &str,
        contenido_viejo: &str,
        contenido_nuevo: &str,
    ) -> (PathBuf, PathBuf, PathBuf) {
        let repo = base.join(format!("repo-{id}"));
        let cfg = base.join("cfg");
        let copias = base.join("copias");
        let copia = copias.join(id);
        fs::create_dir_all(repo.join(".config/sway")).unwrap();
        fs::write(repo.join(".config/sway/config"), contenido_nuevo).unwrap();
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), contenido_viejo).unwrap();
        let plan = instalar::planificar(&repo, &cfg).unwrap();
        instalar::aplicar(&plan, &copia).unwrap();
        (cfg, copias, copia)
    }

    #[test]
    fn confirmar_antes_del_vencimiento_cancela_rollback() {
        let base = tmp("confirmar");
        let (cfg, copias, _) = instalar_fixture(&base, "c1", "viejo", "nuevo");
        let pending = base.join("pending.json");

        escribir_pendiente_en(&pending, "c1", "Sway", &cfg, 1000, 30).unwrap();
        assert_eq!(
            evaluar_watchdog_en(&pending, &copias, "c1", 1010, false).unwrap(),
            None
        );
        confirmar_cambio_en(&pending).unwrap();
        assert!(!pending.exists());
        assert_eq!(
            evaluar_watchdog_en(&pending, &copias, "c1", 2000, false).unwrap(),
            Some(EstadoWatchdog::Confirmado)
        );
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "nuevo"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn expiracion_revierte_automaticamente_y_borra_pending() {
        let base = tmp("expira");
        let (cfg, copias, _) = instalar_fixture(&base, "c2", "viejo", "nuevo");
        let pending = base.join("pending.json");

        escribir_pendiente_en(&pending, "c2", "Sway", &cfg, 1000, 30).unwrap();
        assert_eq!(
            evaluar_watchdog_en(&pending, &copias, "c2", 1030, false).unwrap(),
            Some(EstadoWatchdog::Revertido("c2".into()))
        );
        assert!(!pending.exists());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "viejo"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn panic_usa_pending_si_existe_y_sino_la_copia_mas_reciente() {
        let base = tmp("panic");
        let (cfg, copias, _) = instalar_fixture(&base, "copia-a", "estado-0", "estado-1");
        let pending = base.join("pending.json");

        // Caso 1: con pending.json.
        escribir_pendiente_en(&pending, "copia-a", "Sway", &cfg, 500, 30).unwrap();
        let r1 = revertir_ahora_en(&pending, &copias, &cfg, false).unwrap();
        assert!(r1.origen_pendiente);
        assert_eq!(r1.copia_id, "copia-a");
        assert!(!pending.exists());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "estado-0"
        );

        // Caso 2: sin pending.json, cae a la copia válida más reciente.
        let repo2 = base.join("repo-2");
        fs::create_dir_all(repo2.join(".config/sway")).unwrap();
        fs::write(repo2.join(".config/sway/config"), "estado-2").unwrap();
        let plan2 = instalar::planificar(&repo2, &cfg).unwrap();
        instalar::aplicar(&plan2, &copias.join("copia-b")).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "estado-2"
        );

        let r2 = revertir_ahora_en(&pending, &copias, &cfg, false).unwrap();
        assert!(!r2.origen_pendiente);
        assert_eq!(r2.copia_id, "copia-b");
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "estado-0"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn rechaza_copia_id_con_path_traversal() {
        let base = tmp("traversal");
        let pending = base.join("pending.json");
        let cfg = base.join("cfg");
        fs::create_dir_all(&cfg).unwrap();

        for malo in ["", ".", "..", "../fuera", "a/b", "a\\b", ".oculta"] {
            assert!(!copia_id_seguro(malo), "debió rechazar {malo:?}");
            assert!(escribir_pendiente_en(&pending, malo, "Sway", &cfg, 1, 30).is_err());
        }

        // pending.json manipulado en disco tampoco se acepta.
        fs::write(
            &pending,
            format!(
                r#"{{"copia_id":"../fuera","plataforma":"Sway","destino":"{}","expira_unix":1}}"#,
                cfg.display()
            ),
        )
        .unwrap();
        assert!(
            evaluar_watchdog_en(&pending, &base.join("copias"), "../fuera", 10, false).is_err()
        );
        assert!(revertir_ahora_en(&pending, &base.join("copias"), &cfg, false).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn extender_pendiente_aumenta_plazo_y_valida_copia_id() {
        let base = tmp("extender");
        let pending = base.join("pending.json");
        let cfg = base.join("config");
        fs::create_dir_all(&cfg).unwrap();
        let p = escribir_pendiente_en(&pending, "demo-1", "Hyprland", &cfg, 1000, 30).unwrap();
        assert_eq!(p.expira_unix, 1030);
        let ext = extender_pendiente_en(&pending, "demo-1", 1010, 30).unwrap();
        assert_eq!(ext.expira_unix, 1060);
        assert!(extender_pendiente_en(&pending, "otra", 1010, 30).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
