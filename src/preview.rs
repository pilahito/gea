//! Motor de IPC nativo del compositor y Vista previa en vivo (demo temporal con auto-rollback).
//!
//! - Hyprland: comunicación directa con el socket Unix IPC
//!   (`$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`), sin lanzar procesos
//!   externos cuando el socket está disponible.
//! - KDE/KWin, Sway y Niri: interfaz extensible con tolerancia a fallos.
//! - Demo temporal: guarda snapshot previo, usa `rollback::iniciar_transaccion_con_servicios`
//!   como proceso guardián independiente y permite confirmar (`Aplicar definitivamente`) o
//!   cancelar (`Salir / Saltar demo`) al instante.

use crate::{biblioteca, hardware, instalar, rollback, rutas, sistema};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Compositor detectado para operaciones IPC nativas en vivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorIpc {
    Hyprland,
    KdeKwin,
    Sway,
    Niri,
    Otro(String),
}

impl CompositorIpc {
    pub fn detectar_actual() -> Self {
        Self::desde_entorno(
            std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok().as_deref(),
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
            std::env::var("SWAYSOCK").ok().as_deref(),
            std::env::var("NIRI_SOCKET").ok().as_deref(),
        )
    }

    pub fn desde_entorno(
        hypr_sig: Option<&str>,
        xdg_desktop: Option<&str>,
        sway_sock: Option<&str>,
        niri_sock: Option<&str>,
    ) -> Self {
        if hypr_sig.is_some_and(|s| !s.trim().is_empty()) {
            return Self::Hyprland;
        }
        if sway_sock.is_some_and(|s| !s.trim().is_empty()) {
            return Self::Sway;
        }
        if niri_sock.is_some_and(|s| !s.trim().is_empty()) {
            return Self::Niri;
        }
        let d = xdg_desktop.unwrap_or("").to_ascii_lowercase();
        if d.contains("hypr") {
            Self::Hyprland
        } else if d.contains("kde") || d.contains("plasma") {
            Self::KdeKwin
        } else if d.contains("sway") {
            Self::Sway
        } else if d.contains("niri") {
            Self::Niri
        } else if !d.is_empty() {
            Self::Otro(d)
        } else {
            Self::Otro("desconocido".to_string())
        }
    }

    pub fn nombre(&self) -> &str {
        match self {
            Self::Hyprland => "Hyprland",
            Self::KdeKwin => "KDE Plasma",
            Self::Sway => "Sway",
            Self::Niri => "Niri",
            Self::Otro(s) => s.as_str(),
        }
    }
}

/// Resuelve la ruta del socket Unix IPC nativo de Hyprland si existe en el entorno actual.
pub fn ruta_socket_hyprland() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    if runtime.is_empty() || sig.is_empty() {
        return None;
    }
    let ruta = PathBuf::from(runtime)
        .join("hypr")
        .join(sig)
        .join(".socket.sock");
    ruta.exists().then_some(ruta)
}

/// Envía un comando en texto plano a un socket Unix IPC de Hyprland con timeout defensivo.
pub fn hyprland_enviar_socket(socket: &Path, comando: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(socket)
        .map_err(|e| format!("no se pudo conectar al socket IPC: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream
        .write_all(comando.as_bytes())
        .map_err(|e| format!("no se pudo enviar comando IPC: {e}"))?;
    let mut respuesta = String::new();
    stream
        .read_to_string(&mut respuesta)
        .map_err(|e| format!("no se pudo leer respuesta IPC: {e}"))?;
    Ok(respuesta)
}

/// Envía un comando por IPC nativo a Hyprland (con timeout seguro).
pub fn hyprland_enviar(comando: &str) -> Result<String, String> {
    if let Some(sock) = ruta_socket_hyprland() {
        return hyprland_enviar_socket(&sock, comando);
    }
    Err("no se encontró el socket IPC activo de Hyprland".into())
}

/// Envía una tanda de comandos `keyword` por el socket Unix de Hyprland (`[[BATCH]]`).
pub fn hyprland_batch_en_vivo(comandos: &[&str]) -> Result<String, String> {
    if comandos.is_empty() {
        return Ok(String::new());
    }
    let carga = format!("[[BATCH]]{}", comandos.join(";"));
    hyprland_enviar(&carga)
}

/// Recarga el compositor activo usando IPC nativo cuando está disponible.
pub fn recargar_en_vivo(compositor: &CompositorIpc) -> Result<(), String> {
    match compositor {
        CompositorIpc::Hyprland => {
            if let Some(sock) = ruta_socket_hyprland() {
                let resp = hyprland_enviar_socket(&sock, "reload")?;
                if resp.trim().eq_ignore_ascii_case("ok") || resp.trim().is_empty() {
                    return Ok(());
                }
                return Err(format!("Hyprland IPC respondió: {}", resp.trim()));
            }
            match rollback::recargar_compositor("Hyprland") {
                None => Ok(()),
                Some(e) => Err(e),
            }
        }
        CompositorIpc::KdeKwin => recargar_kwin(),
        CompositorIpc::Sway => match rollback::recargar_compositor("Sway") {
            None => Ok(()),
            Some(e) => Err(e),
        },
        CompositorIpc::Niri => match rollback::recargar_compositor("Niri") {
            None => Ok(()),
            Some(e) => Err(e),
        },
        CompositorIpc::Otro(n) => match rollback::recargar_compositor(n) {
            None => Ok(()),
            Some(e) => Err(e),
        },
    }
}

/// Recarga la configuración de KWin vía D-Bus (`qdbus6` / `qdbus`).
fn recargar_kwin() -> Result<(), String> {
    for bin in ["qdbus6", "qdbus", "gdbus"] {
        let salida = if bin == "gdbus" {
            Command::new(bin)
                .args([
                    "call",
                    "--session",
                    "--dest",
                    "org.kde.KWin",
                    "--object-path",
                    "/KWin",
                    "--method",
                    "org.kde.KWin.reconfigure",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
        } else {
            Command::new(bin)
                .args(["org.kde.KWin", "/KWin", "reconfigure"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
        };
        if let Ok(out) = salida {
            if out.status.success() {
                return Ok(());
            }
        }
    }
    Err("no se encontró qdbus6/qdbus/gdbus operativo para recargar KWin".into())
}

/// Aplica un ajuste puntual en vivo sobre el compositor activo sin modificar archivos en disco.
pub fn aplicar_ajuste_en_vivo(clave: &str, valor: &str) -> Result<(), String> {
    if clave.contains([';', '\n', '\r']) || valor.contains([';', '\n', '\r']) {
        return Err("carácter no permitido en ajuste en vivo".into());
    }
    match CompositorIpc::detectar_actual() {
        CompositorIpc::Hyprland => hyprland_enviar(&format!("keyword {clave} {valor}")).map(|_| ()),
        other => Err(format!(
            "el ajuste instantáneo en memoria aún no está implementado para {}",
            other.nombre()
        )),
    }
}

/// Modo de la demo temporal en vivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModoDemo {
    /// Se copiaron archivos temporales sobre `~/.config` con copia SHA-256 + guardián de rollback.
    PerfilEnDisco { copia_id: String, destino: String },
    /// Se aplicaron ajustes únicamente en memoria vía IPC del compositor.
    EnMemoria,
}

/// Estado persistido de la demo temporal activa (`$XDG_DATA_HOME/gea/demo_activa.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoDemo {
    pub nombre: String,
    pub compositor: String,
    pub duracion_seg: u64,
    pub expira_unix: u64,
    pub modo: ModoDemo,
}

pub const AVISO_TIEMPO_AGOTADO: &str =
    "Ha acabado el tiempo. Se ha revertido automáticamente a tu configuración anterior.";

pub fn ruta_demo_activa() -> PathBuf {
    rutas::dir_datos().join("demo_activa.json")
}

fn ahora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn guardar_demo_en(ruta: &Path, demo: &EstadoDemo) -> Result<(), String> {
    if std::fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("demo_activa.json no puede ser un enlace simbólico".into());
    }
    biblioteca::guardar_json(ruta, demo)
}

pub fn leer_demo_en(ruta: &Path) -> Option<EstadoDemo> {
    if std::fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    let b = std::fs::read(ruta).ok()?;
    serde_json::from_slice(&b).ok()
}

pub fn limpiar_demo_en(ruta: &Path) {
    if std::fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file()) {
        let _ = std::fs::remove_file(ruta);
    }
}

/// Inicia una demo temporal no destructiva de un repositorio/perfil descargado.
///
/// Usa la duración configurada en `sistema.json` (`rollback_segundos`) salvo que se indique otra,
/// crea una copia de seguridad verificada con SHA-256, activa el watchdog desacoplado y recarga
/// el compositor por IPC nativo.
pub fn iniciar_demo_perfil(
    origen: &Path,
    destino: &Path,
    copias_dir: &Path,
    nombre: &str,
    segundos_override: Option<u64>,
) -> Result<(EstadoDemo, Option<String>), String> {
    let sys = sistema::cargar();
    let segs = segundos_override
        .unwrap_or(sys.rollback_segundos)
        .clamp(sistema::ROLLBACK_MIN, sistema::ROLLBACK_MAX);
    let mut plan = instalar::planificar(origen, destino)?;
    let dudas = plan.dudosas.clone();
    instalar::incluir(&mut plan, &dudas, destino);
    if plan.pasos.is_empty() {
        return Err(
            "no hay archivos de configuración reconocidos para la vista previa en vivo".into(),
        );
    }

    let sello = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let copia_id = format!("demo-{sello}");
    let copia = copias_dir.join(&copia_id);
    let dir_hw = hardware::dir_hardware();
    if sys.proteger_hardware {
        let _ = hardware::capturar_hardware(destino, &dir_hw, false);
        let _ = instalar::aplicar_con_hardware(&plan, &copia, &dir_hw)?;
    } else {
        let _ = instalar::aplicar(&plan, &copia)?;
    }

    let comp = CompositorIpc::detectar_actual();
    let plat = plan
        .plataformas
        .first()
        .map(|p| p.nombre.to_string())
        .unwrap_or_else(|| comp.nombre().to_string());

    let (_, aviso_rb) =
        rollback::iniciar_transaccion_con_servicios(&copia_id, &plat, destino, segs, &[])?;
    let aviso_ipc = recargar_en_vivo(&comp).err().or(aviso_rb);

    let estado = EstadoDemo {
        nombre: nombre.to_string(),
        compositor: plat,
        duracion_seg: segs,
        expira_unix: ahora_unix().saturating_add(segs),
        modo: ModoDemo::PerfilEnDisco {
            copia_id,
            destino: destino.to_string_lossy().into_owned(),
        },
    };
    guardar_demo_en(&ruta_demo_activa(), &estado)?;
    Ok((estado, aviso_ipc))
}

/// Inicia una demo temporal exclusivamente en memoria (ej. presets de dock/bordes/gaps/blur).
pub fn iniciar_demo_en_memoria(
    nombre: &str,
    comandos_hyprland: &[&str],
    segundos_override: Option<u64>,
) -> Result<EstadoDemo, String> {
    let sys = sistema::cargar();
    let segs = segundos_override
        .unwrap_or(sys.rollback_segundos)
        .clamp(sistema::ROLLBACK_MIN, sistema::ROLLBACK_MAX);
    let comp = CompositorIpc::detectar_actual();
    if comp != CompositorIpc::Hyprland {
        return Err(format!(
            "la vista previa en memoria requiere Hyprland IPC activo (detectado: {})",
            comp.nombre()
        ));
    }
    hyprland_batch_en_vivo(comandos_hyprland)?;
    let estado = EstadoDemo {
        nombre: nombre.to_string(),
        compositor: comp.nombre().to_string(),
        duracion_seg: segs,
        expira_unix: ahora_unix().saturating_add(segs),
        modo: ModoDemo::EnMemoria,
    };
    guardar_demo_en(&ruta_demo_activa(), &estado)?;
    Ok(estado)
}

/// Consolida la demo activa («Aplicar definitivamente»).
pub fn confirmar_demo() -> Result<(), String> {
    let ruta = ruta_demo_activa();
    if let Some(d) = leer_demo_en(&ruta) {
        if matches!(d.modo, ModoDemo::PerfilEnDisco { .. }) {
            rollback::confirmar_cambio()?;
        }
    } else {
        let _ = rollback::confirmar_cambio();
    }
    limpiar_demo_en(&ruta);
    Ok(())
}

/// Revierte la demo activa de inmediato («Salir / Saltar demo» o al expirar el temporizador).
pub fn revertir_demo() -> Result<(), String> {
    let ruta = ruta_demo_activa();
    let demo = leer_demo_en(&ruta);
    match demo.as_ref().map(|d| &d.modo) {
        Some(ModoDemo::EnMemoria) => {
            limpiar_demo_en(&ruta);
            recargar_en_vivo(&CompositorIpc::detectar_actual())
        }
        Some(ModoDemo::PerfilEnDisco { .. }) | None => {
            let res = rollback::revertir_ahora();
            limpiar_demo_en(&ruta);
            res.map(|_| ())
        }
    }
}

/// Extiende la demo activa `extra_seg` segundos adicionales (y sincroniza `pending.json` si
/// el modo es `PerfilEnDisco`).
pub fn extender_demo(extra_seg: u64) -> Result<EstadoDemo, String> {
    let ruta = ruta_demo_activa();
    let Some(mut demo) = leer_demo_en(&ruta) else {
        return Err("no hay ninguna demo activa".into());
    };
    let extra = extra_seg.clamp(5, 300);
    let ahora = ahora_unix();
    let base = demo.expira_unix.max(ahora);
    if let ModoDemo::PerfilEnDisco { copia_id, .. } = &demo.modo {
        let pend = rollback::extender_pendiente(copia_id, extra)?;
        demo.expira_unix = pend.expira_unix;
    } else {
        demo.expira_unix = base.saturating_add(extra);
    }
    demo.duracion_seg = demo.expira_unix.saturating_sub(ahora).max(1);
    guardar_demo_en(&ruta, &demo)?;
    Ok(demo)
}

/// Segundos restantes de una demo respecto al instante `ahora`.
pub fn segundos_restantes(demo: &EstadoDemo, ahora: u64) -> u64 {
    demo.expira_unix.saturating_sub(ahora)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn dir_tmp(nombre: &str) -> PathBuf {
        let sello = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("gea-preview-{nombre}-{sello}"));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn detecta_compositor_desde_variables_de_entorno() {
        assert_eq!(
            CompositorIpc::desde_entorno(Some("abc"), Some("GNOME"), None, None),
            CompositorIpc::Hyprland
        );
        assert_eq!(
            CompositorIpc::desde_entorno(None, Some("KDE"), None, None),
            CompositorIpc::KdeKwin
        );
        assert_eq!(
            CompositorIpc::desde_entorno(None, Some("sway"), Some("/run/sway.sock"), None),
            CompositorIpc::Sway
        );
        assert_eq!(
            CompositorIpc::desde_entorno(None, None, None, Some("/run/niri.sock")),
            CompositorIpc::Niri
        );
    }

    #[test]
    fn hyprland_enviar_socket_habla_protocolo_unix_real() {
        let d = dir_tmp("sock");
        let sock = d.join(".socket.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let hilo = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut buf = [0u8; 64];
            let n = conn.read(&mut buf).unwrap();
            let recibido = String::from_utf8_lossy(&buf[..n]).to_string();
            conn.write_all(b"ok").unwrap();
            recibido
        });
        let resp = hyprland_enviar_socket(&sock, "reload").unwrap();
        assert_eq!(resp, "ok");
        assert_eq!(hilo.join().unwrap(), "reload");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn estado_demo_guarda_lee_calcula_restante_y_rechaza_symlink() {
        let d = dir_tmp("demo");
        let ruta = d.join("demo_activa.json");
        let demo = EstadoDemo {
            nombre: "Tema Cristal".into(),
            compositor: "Hyprland".into(),
            duracion_seg: 30,
            expira_unix: 1030,
            modo: ModoDemo::EnMemoria,
        };
        guardar_demo_en(&ruta, &demo).unwrap();
        let leida = leer_demo_en(&ruta).unwrap();
        assert_eq!(leida, demo);
        assert_eq!(segundos_restantes(&leida, 1012), 18);
        assert_eq!(segundos_restantes(&leida, 1050), 0);
        limpiar_demo_en(&ruta);
        assert!(leer_demo_en(&ruta).is_none());

        let real = d.join("real.json");
        let link = d.join("link.json");
        std::fs::write(&real, b"{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(guardar_demo_en(&link, &demo).is_err());
        assert!(leer_demo_en(&link).is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ajuste_en_vivo_rechaza_inyeccion_de_comandos() {
        assert!(aplicar_ajuste_en_vivo("general:gaps_in;exec", "5").is_err());
        assert!(aplicar_ajuste_en_vivo("general:gaps_in", "5\nexec foo").is_err());
    }
}
