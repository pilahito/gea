//! Instalar los dotfiles de un repositorio en cualquier plataforma (Hyprland, Sway, Niri, i3…).
//!
//! No traduce nada entre compositores: copia las carpetas del propio repositorio a
//! `~/.config`, haciendo antes copia de lo que ya existe. Por defecto solo SIMULA.

use crate::motor;
use crate::plataforma::{self, Detectada};
use crate::sha256;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const VERSION_MANIFIESTO: u32 = 1;
pub const ARCHIVO_MANIFIESTO_JSON: &str = "manifiesto.json";
pub const ARCHIVO_MANIFIESTO_JSON_PENDIENTE: &str = "manifiesto-pendiente.json";
pub const ARCHIVO_MANIFIESTO_JSON_RESTAURADO: &str = "manifiesto-restaurado.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifiesto {
    pub version: u32,
    pub fecha_utc: String,
    pub destino: String,
    pub entradas: Vec<EntradaManifiesto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntradaManifiesto {
    pub tipo: String,
    pub nombre: String,
    /// Directorio padre alternativo (p. ej. `~/.local/bin` para scripts de `bin/`).
    /// Si es `None`, usa `Manifiesto.destino` (normalmente `~/.config`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destino_dir: Option<String>,
    #[serde(default)]
    pub hashes_copia: BTreeMap<String, String>,
    #[serde(default)]
    pub hashes_instalados: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paso {
    pub origen: PathBuf,
    pub destino: PathBuf,
    /// Ya existe en el destino: se moverá a la copia de seguridad antes.
    pub reemplaza: bool,
}

#[derive(Debug)]
pub struct Plan {
    pub plataformas: Vec<Detectada>,
    /// Carpeta del repositorio que hace de `~/.config`.
    pub raiz_config: PathBuf,
    pub pasos: Vec<Paso>,
    /// Sesiones que no están instaladas (hay que instalarlas aparte, con contraseña).
    pub sesiones_faltan: Vec<&'static str>,
    /// Carpetas omitidas por no estar junto a un .config: no se pueden verificar.
    pub dudosas: Vec<String>,
    /// Pantalla de inicio (greetd, sddm…): requiere administrador y nunca se aplica sola.
    pub de_sistema: Vec<String>,
    /// Motores de shell que usa el repositorio (Quickshell, pleamar, EWW, AGS, Ignis, Waybar).
    pub motores: Vec<motor::Detectado>,
    /// Motores que el repositorio usa y no están instalados (se instalan aparte, con contraseña).
    pub motores_faltan: Vec<&'static str>,
}

/// Carpetas que nunca se copian aunque estén junto a la configuración.
const IGNORAR: &[&str] = &[
    ".git",
    ".github",
    "screenshots",
    "assets",
    "preview",
    "docs",
    "dconf", // La base de datos binaria no se sustituye como dotfile.
];

/// Gestores de pantalla de inicio: sus carpetas están en /etc o /usr y necesitan administrador.
const SISTEMA: &[&str] = &["greetd", "sddm", "lightdm", "gdm"];

/// Carpetas sensibles que pueden arrancar servicios o apps al iniciar sesión: se desmarcan por defecto.
pub const SENSIBLES: &[&str] = &["systemd", "autostart"];

/// Subcarpeta interna en la copia de seguridad para archivos restaurables en `~/.local/bin`.
const SUBDIR_COPIA_BIN: &str = "__bin";

/// Devuelve `true` si el nombre corresponde a una carpeta sensible (`systemd`, `autostart`).
pub fn es_carpeta_sensible(nombre: &str) -> bool {
    let n = nombre.to_ascii_lowercase();
    SENSIBLES.iter().any(|s| n == *s)
}

/// Calcula `~/.local/bin` asociado a un `destino_config` dado, sin rutas hardcodeadas.
pub fn dir_local_bin_para(destino_config: &Path) -> PathBuf {
    if destino_config.file_name().is_some_and(|n| n == ".config") {
        if let Some(home) = destino_config.parent() {
            return home.join(".local").join("bin");
        }
    }
    if let (Some(home), Some(cfg_env)) = (
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::var_os("XDG_CONFIG_HOME"),
    ) {
        if destino_config == Path::new(&cfg_env) {
            return home.join(".local").join("bin");
        }
    }
    destino_config
        .parent()
        .map(|p| p.join(".local").join("bin"))
        .unwrap_or_else(|| PathBuf::from(".local").join("bin"))
}

/// Devuelve `true` si la ruta termina exactamente en `.local/bin`.
pub fn es_destino_local_bin(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| n == "bin")
        && dir
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|n| n == ".local")
}

/// Carpetas que pueden acompañar a `~/.config` en una misma instalación: `~/.local/bin` y, para
/// los shells que viven un nivel más adentro, `~/.config/quickshell`.
fn es_destino_alternativo(dir: &Path) -> bool {
    es_destino_local_bin(dir) || dir.ends_with(".config/quickshell")
}

/// Carpeta principal de un plan: `~/.config` si algo va allí; si no, la del primer componente.
fn raiz_de_plan(plan: &Plan) -> Option<&Path> {
    let padres = || plan.pasos.iter().filter_map(|p| p.destino.parent());
    padres()
        .find(|d| !es_destino_alternativo(d))
        .or_else(|| padres().find(|d| !es_destino_local_bin(d)))
        .or_else(|| padres().next())
}

/// Decide si un componente debe aparecer marcado por defecto en el diálogo «Componentes».
/// Desmarca carpetas sensibles (`systemd`, `autostart`) y elementos cuya dependencia no esté instalada.
pub fn seleccionado_por_defecto(nombre: &str, faltantes: &[&str]) -> bool {
    if es_carpeta_sensible(nombre) {
        return false;
    }
    let nom = nombre.to_ascii_lowercase();
    let es_kwin = nom == "kwin" || nom.starts_with("kwin");
    if es_kwin
        && faltantes.iter().any(|d| {
            let dl = d.to_ascii_lowercase();
            dl.contains("kde") || dl.contains("plasma") || dl.contains("kwin")
        })
    {
        return false;
    }
    !faltantes.iter().any(|dep| {
        let d = dep.to_ascii_lowercase();
        nom == d || nom.contains(&d) || d.contains(&nom)
    })
}

/// Busca directorios .config explícitos sin seguir enlaces simbólicos.
/// Una raíz ambigua requiere elegir un perfil; nunca se decide por orden arbitrario.
fn raiz_config_generica(repo: &Path) -> Result<PathBuf, String> {
    let mut cola = std::collections::VecDeque::from([(repo.to_path_buf(), 0)]);
    let mut candidatas = Vec::new();
    while let Some((dir, nivel)) = cola.pop_front() {
        if dir.file_name().is_some_and(|n| n == ".config") {
            candidatas.push(dir);
            continue;
        }
        if nivel >= 5 {
            continue;
        }
        let Ok(entradas) = fs::read_dir(&dir) else {
            continue;
        };
        for e in entradas.filter_map(Result::ok) {
            if e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != ".git" {
                cola.push_back((e.path(), nivel + 1));
            }
        }
    }
    match candidatas.len() {
        1 => Ok(candidatas.remove(0)),
        0 => {
            let config_raiz = repo.join("config");
            if dir_real(&config_raiz) {
                Ok(config_raiz)
            } else {
                Err(crate::idioma::dos(
                    "este proyecto no trae un tema que se pueda abrir (falta la carpeta .config). Si es un instalador, busca el repositorio de sus dotfiles",
                    "this project has no theme that can be opened (.config folder missing). If it is an installer, look for its dotfiles repository",
                )
                .into())
            }
        }
        _ => Err("hay varias raíces .config: analiza una carpeta de perfil por separado".into()),
    }
}

/// Añade los hijos reales de `repo/bin` como pasos individuales hacia `~/.local/bin/<item>`.
fn expandir_dir_bin(dir_bin: &Path, local_bin: &Path, pasos: &mut Vec<Paso>) {
    let Ok(rd) = fs::read_dir(dir_bin) else {
        return;
    };
    let mut items: Vec<_> = rd.filter_map(Result::ok).collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        let nombre = e.file_name();
        let n = nombre.to_string_lossy();
        if n == ".git" || !nombre_seguro(&n) {
            continue;
        }
        let Ok(ft) = e.file_type() else {
            continue;
        };
        if !(ft.is_file() || ft.is_dir()) {
            continue;
        }
        let destino = local_bin.join(&nombre);
        if pasos.iter().any(|p| p.destino == destino) {
            continue;
        }
        pasos.push(Paso {
            origen: e.path(),
            reemplaza: existe(&destino),
            destino,
        });
    }
}

/// Añade las subcarpetas/archivos reales de `repo/config` hacia `~/.config/<subcarpeta>`.
fn expandir_dir_config(
    dir_cfg: &Path,
    destino_config: &Path,
    pasos: &mut Vec<Paso>,
    de_sistema: &mut Vec<String>,
) {
    let Ok(rd) = fs::read_dir(dir_cfg) else {
        return;
    };
    let mut items: Vec<_> = rd
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_ok_and(|t| {
                t.is_dir()
                    || (t.is_file()
                        && e.file_name()
                            .to_str()
                            .is_some_and(plataforma::archivo_config))
            })
        })
        .collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        let nombre = e.file_name();
        let n = nombre.to_string_lossy();
        if IGNORAR.contains(&n.as_ref()) {
            continue;
        }
        if SISTEMA.contains(&n.as_ref()) {
            if !de_sistema.iter().any(|s| s == n.as_ref()) {
                de_sistema.push(n.to_string());
            }
            continue;
        }
        let destino = destino_config.join(&nombre);
        if pasos.iter().any(|p| p.destino == destino) {
            continue;
        }
        pasos.push(Paso {
            origen: e.path(),
            reemplaza: existe(&destino),
            destino,
        });
    }
}

/// Un repositorio con `shell.qml` en la raíz es, entero, una configuración de Quickshell.
fn plan_quickshell_en_raiz(repo: &Path, destino_config: &Path) -> Option<Plan> {
    if tipo_real(&repo.join("shell.qml")) != Some(false) {
        return None;
    }
    let nombre = repo
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| nombre_seguro(n))?;
    let destino = destino_config.join("quickshell").join(nombre);
    let falta = !motor::motor_instalado("Quickshell");
    Some(Plan {
        plataformas: Vec::new(),
        raiz_config: repo.to_path_buf(),
        pasos: vec![Paso {
            origen: repo.to_path_buf(),
            reemplaza: existe(&destino),
            destino,
        }],
        sesiones_faltan: Vec::new(),
        dudosas: Vec::new(),
        de_sistema: Vec::new(),
        motores: vec![motor::Detectado {
            nombre: "Quickshell",
            carpeta: repo.to_path_buf(),
        }],
        motores_faltan: falta.then_some("Quickshell").into_iter().collect(),
    })
}

/// La raíz reconocida contiene un compositor o motor; la genérica solo lista
/// candidatos que el usuario deberá incluir explícitamente, sin aplicar nada por defecto.
pub fn planificar(repo: &Path, destino_config: &Path) -> Result<Plan, String> {
    if crate::componentes::es_chezmoi(repo) {
        return Err("Repositorio Chezmoi: requiere materializar y revisar las plantillas antes de copiar. Gea no ejecuta sus scripts automáticamente.".into());
    }
    if let Some(plan) = plan_quickshell_en_raiz(repo, destino_config) {
        return Ok(plan);
    }
    let plataformas = plataforma::detectar_plataformas(repo);
    let motores = motor::detectar_motores(repo);
    let principal = plataformas
        .first()
        .map(|p| p.carpeta.clone())
        .or_else(|| motores.first().map(|m| m.carpeta.clone()));
    let raiz_config = match &principal {
        Some(dir) => dir
            .parent()
            .ok_or("la carpeta de la plataforma no tiene carpeta superior")?
            .to_path_buf(),
        None => raiz_config_generica(repo)?,
    };

    let mut pasos = Vec::new();
    let mut dudosas = Vec::new();
    let mut de_sistema = Vec::new();
    let local_bin = dir_local_bin_para(destino_config);
    let con_config = raiz_config
        .file_name()
        .is_some_and(|n| n == ".config" || (n == "config" && raiz_config.parent() == Some(repo)));
    let mut entradas: Vec<_> = fs::read_dir(&raiz_config)
        .map_err(|e| format!("no se pudo leer {}: {e}", raiz_config.display()))?
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_ok_and(|t| {
                t.is_dir()
                    || (t.is_file()
                        && e.file_name()
                            .to_str()
                            .is_some_and(plataforma::archivo_config))
            })
        })
        .collect();
    entradas.sort_by_key(|e| e.file_name());
    for e in entradas {
        let nombre = e.file_name();
        let n = nombre.to_string_lossy();
        if IGNORAR.contains(&n.as_ref()) {
            continue;
        }
        if SISTEMA.contains(&n.as_ref()) {
            de_sistema.push(n.to_string());
            continue;
        }
        // `config/` en la raíz del repo nunca se copia a `~/.config/config`: se expanden sus subcarpetas.
        if !con_config
            && raiz_config == repo
            && n == "config"
            && e.file_type().is_ok_and(|t| t.is_dir())
        {
            expandir_dir_config(&e.path(), destino_config, &mut pasos, &mut de_sistema);
            continue;
        }
        // `bin/` en la raíz del repo nunca se copia a `~/.config/bin`: se mapea a `~/.local/bin/`.
        if !con_config
            && raiz_config == repo
            && n == "bin"
            && e.file_type().is_ok_and(|t| t.is_dir())
        {
            expandir_dir_bin(&e.path(), &local_bin, &mut pasos);
            continue;
        }
        if principal.is_none()
            || (!con_config
                && Some(nombre.as_os_str()) != principal.as_ref().and_then(|p| p.file_name()))
        {
            dudosas.push(n.to_string());
            continue;
        }
        let es_shell_qml_alterno = !con_config
            && nombre == "shell"
            && principal
                .as_ref()
                .is_some_and(|p| p.file_name().is_some_and(|f| f == "shell"))
            && motores.iter().any(|m| {
                m.nombre == "Quickshell" && principal.as_ref().is_some_and(|p| p == &m.carpeta)
            });
        let destino = if es_shell_qml_alterno {
            let slug = repo
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| {
                    !s.is_empty()
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                })
                .unwrap_or("quickshell-app");
            destino_config.join("quickshell").join(slug)
        } else {
            destino_config.join(&nombre)
        };
        if pasos.iter().any(|p| p.destino == destino) {
            continue;
        }
        pasos.push(Paso {
            origen: e.path(),
            reemplaza: existe(&destino),
            destino,
        });
    }

    // Si `raiz_config` era `.config` o `config/`, comprobar también `repo/bin/` en la raíz.
    if con_config {
        let dir_bin_raiz = repo.join("bin");
        if dir_real(&dir_bin_raiz) {
            expandir_dir_bin(&dir_bin_raiz, &local_bin, &mut pasos);
        }
    }

    let mut sesiones_faltan = Vec::new();
    for d in &plataformas {
        if !plataforma::sesion_instalada(d.nombre) && !sesiones_faltan.contains(&d.nombre) {
            sesiones_faltan.push(d.nombre);
        }
    }
    for p in &pasos {
        let nom = p
            .destino
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if nom == "niri"
            && !plataforma::sesion_instalada("Niri")
            && !sesiones_faltan.contains(&"Niri")
        {
            sesiones_faltan.push("Niri");
        }
        if (nom == "kwin" || nom.starts_with("kwin"))
            && !plataforma::sesion_instalada("KDE Plasma")
            && !sesiones_faltan.contains(&"KDE Plasma")
        {
            sesiones_faltan.push("KDE Plasma");
        }
    }
    let mut motores_faltan = Vec::new();
    for m in &motores {
        if !motor::motor_instalado(m.nombre) && !motores_faltan.contains(&m.nombre) {
            motores_faltan.push(m.nombre);
        }
    }
    Ok(Plan {
        plataformas,
        raiz_config,
        pasos,
        sesiones_faltan,
        dudosas,
        de_sistema,
        motores,
        motores_faltan,
    })
}

fn copiar_dir(origen: &Path, destino: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destino)?;
    for e in fs::read_dir(origen)? {
        let e = e?;
        if e.file_name() == ".git" {
            continue;
        }
        let tipo = e.file_type()?;
        let d = destino.join(e.file_name());
        if tipo.is_dir() {
            copiar_dir(&e.path(), &d)?;
        } else if tipo.is_file() {
            fs::copy(e.path(), &d)?;
        }
        // Los enlaces simbólicos se omiten a propósito: podrían apuntar fuera del repositorio.
    }
    Ok(())
}

/// Añade a la instalación las carpetas dudosas que el usuario haya elegido por nombre.
pub fn incluir(plan: &mut Plan, nombres: &[String], destino_config: &Path) {
    let local_bin = dir_local_bin_para(destino_config);
    for n in nombres {
        if let Some(pos) = plan.dudosas.iter().position(|d| d == n) {
            plan.dudosas.remove(pos);
            let origen = plan.raiz_config.join(n);
            if n == "config" && dir_real(&origen) {
                expandir_dir_config(
                    &origen,
                    destino_config,
                    &mut plan.pasos,
                    &mut plan.de_sistema,
                );
                continue;
            }
            if n == "bin" && dir_real(&origen) {
                expandir_dir_bin(&origen, &local_bin, &mut plan.pasos);
                continue;
            }
            if tipo_real(&origen).is_none()
                || (tipo_real(&origen) == Some(false) && !plataforma::archivo_config(n))
            {
                continue;
            }
            let destino = destino_config.join(n);
            if plan.pasos.iter().any(|p| p.destino == destino) {
                continue;
            }
            plan.pasos.push(Paso {
                origen,
                reemplaza: existe(&destino),
                destino,
            });
        }
    }
}

/// Cambia la pantalla de inicio pidiendo permiso a Polkit (pkexec). Gea nunca usa sudo.
/// Requiere instalar antes el ayudante (ver polkit/INSTALAR.md).
pub fn aplicar_pantalla_inicio(origen: &Path) -> Result<String, String> {
    let ayudante = Path::new("/usr/lib/gea/gea-aplicar-pantalla-inicio");
    if !ayudante.is_file() {
        return Err(
            "falta el ayudante de Polkit: instálalo como se indica en polkit/INSTALAR.md".into(),
        );
    }
    let salida = std::process::Command::new("pkexec")
        .arg(ayudante)
        .arg(origen)
        .output()
        .map_err(|e| format!("no se pudo ejecutar pkexec: {e}"))?;
    if salida.status.success() {
        Ok(String::from_utf8_lossy(&salida.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&salida.stderr).trim().to_string())
    }
}

/// Solo admite un nombre de carpeta, nunca una ruta ni un destino de sistema.
fn nombre_seguro(n: &str) -> bool {
    !n.is_empty()
        && n != "."
        && n != ".."
        && !n.contains(['/', '\\', '\n', '\r', '\0'])
        && !SISTEMA.contains(&n)
        && !IGNORAR.contains(&n)
        && !n.starts_with(".gea-")
        && !matches!(
            n,
            "destino.txt"
                | "manifiesto.txt"
                | "manifiesto-pendiente.txt"
                | "manifiesto-restaurado.txt"
                | ARCHIVO_MANIFIESTO_JSON
                | ARCHIVO_MANIFIESTO_JSON_PENDIENTE
                | ARCHIVO_MANIFIESTO_JSON_RESTAURADO
        )
}

fn ruta_relativa_segura(rel: &str) -> bool {
    if rel.is_empty() || rel.contains(['\\', '\0', '\n', '\r']) {
        return false;
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return false;
    }
    let mut tuvo_normal = false;
    for comp in p.components() {
        match comp {
            Component::Normal(_) => tuvo_normal = true,
            _ => return false,
        }
    }
    tuvo_normal
}

fn hash_hex_valido(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn calcular_hashes_dir(
    raiz: &Path,
    actual: &Path,
    salida: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let mut entradas: Vec<_> = fs::read_dir(actual)
        .map_err(|e| format!("no se pudo leer {}: {e}", actual.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    entradas.sort_by_key(|e| e.file_name());
    for e in entradas {
        let ruta = e.path();
        let meta = fs::symlink_metadata(&ruta)
            .map_err(|er| format!("no se pudo inspeccionar {}: {er}", ruta.display()))?;
        let enlace = meta.file_type().is_symlink();
        if meta.is_dir() {
            calcular_hashes_dir(raiz, &ruta, salida)?;
        } else if meta.is_file() || enlace {
            let rel = ruta
                .strip_prefix(raiz)
                .map_err(|er| er.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            if !ruta_relativa_segura(&rel) {
                return Err(format!("ruta relativa no válida: {rel}"));
            }
            // Los enlaces del propio usuario se anotan por su destino, sin seguirlos. Los de un
            // repositorio nunca llegan aquí: `copiar_dir` los omite.
            let digest = if enlace {
                fs::read_link(&ruta).map(|d| {
                    sha256::sha256_bytes(format!("enlace:{}", d.to_string_lossy()).as_bytes())
                })
            } else {
                sha256::sha256_archivo(&ruta)
            }
            .map_err(|er| format!("no se pudo calcular SHA-256 de {}: {er}", ruta.display()))?;
            salida.insert(rel, digest);
        } else {
            return Err(format!(
                "tipo de archivo no permitido en copia: {}",
                ruta.display()
            ));
        }
    }
    Ok(())
}

fn calcular_hashes_entrada(
    ruta: &Path,
    nombre: &str,
    es_archivo: bool,
) -> Result<BTreeMap<String, String>, String> {
    let mut hashes = BTreeMap::new();
    let meta = fs::symlink_metadata(ruta)
        .map_err(|e| format!("no se pudo inspeccionar {}: {e}", ruta.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("enlace simbólico no permitido: {}", ruta.display()));
    }
    if es_archivo {
        if !meta.is_file() {
            return Err(format!("se esperaba archivo regular en {}", ruta.display()));
        }
        let digest = sha256::sha256_archivo(ruta)
            .map_err(|e| format!("no se pudo calcular SHA-256 de {}: {e}", ruta.display()))?;
        hashes.insert(nombre.to_string(), digest);
    } else {
        if !meta.is_dir() {
            return Err(format!("se esperaba directorio en {}", ruta.display()));
        }
        calcular_hashes_dir(ruta, ruta, &mut hashes)?;
    }
    Ok(hashes)
}

fn fecha_utc_iso8601() -> String {
    let segs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dias = (segs / 86_400) as i64;
    let resto = segs % 86_400;
    let hora = resto / 3_600;
    let min = (resto % 3_600) / 60;
    let seg = resto % 60;

    // Conversión de días Unix a fecha civil gregoriana (Howard Hinnant).
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{hora:02}:{min:02}:{seg:02}Z")
}

/// Comprueba si la carpeta contiene un manifiesto completo (`manifiesto.json` o `manifiesto.txt`)
/// que sea archivo regular (no enlace simbólico).
pub fn es_copia_valida(copia: &Path) -> bool {
    let json = copia.join(ARCHIVO_MANIFIESTO_JSON);
    let txt = copia.join("manifiesto.txt");
    fs::symlink_metadata(json).is_ok_and(|m| m.is_file())
        || fs::symlink_metadata(txt).is_ok_and(|m| m.is_file())
}

/// Devuelve el directorio de destino registrado en `manifiesto.json` o `destino.txt`.
pub fn destino_copia(copia: &Path) -> Option<PathBuf> {
    let ruta_json = copia.join(ARCHIVO_MANIFIESTO_JSON);
    if fs::symlink_metadata(&ruta_json).is_ok_and(|m| m.is_file()) {
        if let Ok(texto) = fs::read_to_string(&ruta_json) {
            if let Ok(m) = serde_json::from_str::<Manifiesto>(&texto) {
                if !m.destino.is_empty() {
                    return Some(PathBuf::from(m.destino));
                }
            }
        }
    }
    let ruta_txt = copia.join("destino.txt");
    if fs::symlink_metadata(&ruta_txt).is_ok_and(|m| m.is_file()) {
        if let Ok(s) = fs::read_to_string(&ruta_txt) {
            let s = s.trim();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

fn validar_tipo(tipo: &str) -> Option<(bool, bool)> {
    match tipo {
        "reemplazado" => Some((false, true)),
        "nuevo" => Some((false, false)),
        "reemplazado-archivo" => Some((true, true)),
        "nuevo-archivo" => Some((true, false)),
        _ => None,
    }
}

fn escribir_manifiesto_json(ruta: &Path, m: &Manifiesto) -> Result<(), String> {
    use std::io::Write;
    let bytes = serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?;
    let mut f = fs::File::create(ruta).map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn existe(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}
fn tipo_real(p: &Path) -> Option<bool> {
    let m = fs::symlink_metadata(p).ok()?;
    if m.is_dir() {
        Some(true)
    } else if m.is_file() {
        Some(false)
    } else {
        None
    }
}
fn dir_real(p: &Path) -> bool {
    tipo_real(p) == Some(true)
}
fn copiar_elemento(origen: &Path, destino: &Path) -> std::io::Result<()> {
    match tipo_real(origen) {
        Some(true) => copiar_dir(origen, destino),
        Some(false) => fs::copy(origen, destino).map(|_| ()),
        None => Err(std::io::Error::other("Origen no válido")),
    }
}

/// Ubicación en el repositorio de una ruta relativa a `~/.config` (o la instalada, si no viene).
fn resolver_origen(plan: &Plan, config: &Path, rel: &Path) -> PathBuf {
    plan.pasos
        .iter()
        .find_map(|p| {
            let base = p.destino.strip_prefix(config).ok()?;
            Some(p.origen.join(rel.strip_prefix(base).ok()?))
        })
        .unwrap_or_else(|| config.join(rel))
}

/// Prepara todos los archivos antes de mover una configuración activa. Si falla el cambio,
/// retrocede los movimientos completados. La copia debe ser una carpeta nueva.
/// Soporta pasos hacia `config` (normalmente `~/.config`) y pasos de `bin/` hacia `~/.local/bin`.
pub fn aplicar(plan: &Plan, copia: &Path) -> Result<PathBuf, String> {
    if plan.pasos.is_empty() {
        return Err("No has seleccionado carpetas".into());
    }
    let config = raiz_de_plan(plan).ok_or("destino sin padre")?;
    if !config.exists() {
        fs::create_dir_all(config)
            .map_err(|e| format!("No se pudo crear {}: {e}", config.display()))?;
    }
    let mut claves = std::collections::HashSet::new();
    let mut padres_distintos = Vec::new();
    let mut entradas_manifiesto = Vec::new();
    for p in &plan.pasos {
        let padre = p.destino.parent().ok_or("destino sin padre")?;
        let es_alt = padre != config;
        if es_alt && !es_destino_alternativo(padre) {
            return Err(format!("Plan inválido: {}", p.destino.display()));
        }
        let n = p
            .destino
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("nombre inválido")?;
        let archivo_ok = tipo_real(&p.origen) == Some(false)
            && (plataforma::archivo_config(n) || es_destino_local_bin(padre));
        let dir_ok = tipo_real(&p.origen) == Some(true);
        if !nombre_seguro(n)
            // Lo alternativo comparte carpeta en la copia: dos iguales se pisarían.
            || !claves.insert((es_alt, n.to_string()))
            || !(dir_ok || archivo_ok)
        {
            return Err(format!("Plan inválido: {}", p.destino.display()));
        }
        if p.reemplaza != existe(&p.destino)
            || (p.reemplaza && tipo_real(&p.destino) != tipo_real(&p.origen))
        {
            return Err(format!(
                "Destino cambiado o no es directorio real: {}. Revisa de nuevo el plan.",
                p.destino.display()
            ));
        }
        if !padres_distintos.iter().any(|d: &PathBuf| d == padre) {
            if existe(padre) && !dir_real(padre) {
                return Err("Destino raíz no es un directorio real".into());
            }
            fs::create_dir_all(padre).map_err(|e| e.to_string())?;
            padres_distintos.push(padre.to_path_buf());
        }
        let tipo = match (p.reemplaza, tipo_real(&p.origen)) {
            (true, Some(false)) => "reemplazado-archivo",
            (false, Some(false)) => "nuevo-archivo",
            (true, _) => "reemplazado",
            (false, _) => "nuevo",
        };
        entradas_manifiesto.push(EntradaManifiesto {
            tipo: tipo.to_string(),
            nombre: n.to_string(),
            destino_dir: if es_alt {
                Some(padre.to_string_lossy().into_owned())
            } else {
                None
            },
            hashes_copia: BTreeMap::new(),
            hashes_instalados: BTreeMap::new(),
        });
    }
    if existe(config) && !dir_real(config) {
        return Err("Destino raíz no es un directorio real".into());
    }
    fs::create_dir_all(config).map_err(|e| e.to_string())?;
    let padre_copia = copia.parent().ok_or("copia sin padre")?;
    fs::create_dir_all(padre_copia).map_err(|e| e.to_string())?;
    if existe(copia) {
        return Err("La copia ya existe: no se sobrescribirá".into());
    }
    let sello = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let nombre_temp = format!(".gea-transaccion-{}-{sello}", std::process::id());
    let mut temporales: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for padre in &padres_distintos {
        let t = padre.join(&nombre_temp);
        if let Err(e) = fs::create_dir(&t) {
            for creado in temporales.values() {
                let _ = fs::remove_dir_all(creado);
            }
            return Err(e.to_string());
        }
        temporales.insert(padre.clone(), t);
    }
    let limpiar_temporales = |temps: &BTreeMap<PathBuf, PathBuf>| {
        for t in temps.values() {
            let _ = fs::remove_dir_all(t);
        }
    };
    // La preparación no toca los destinos reales.
    for (p, em) in plan.pasos.iter().zip(entradas_manifiesto.iter_mut()) {
        let Some(padre) = p.destino.parent() else {
            limpiar_temporales(&temporales);
            return Err(format!("Destino sin padre: {}", p.destino.display()));
        };
        let Some(n) = p.destino.file_name() else {
            limpiar_temporales(&temporales);
            return Err(format!(
                "Ruta de destino sin nombre: {}",
                p.destino.display()
            ));
        };
        let Some(temporal) = temporales.get(padre) else {
            limpiar_temporales(&temporales);
            return Err("No hay carpeta temporal para el destino".into());
        };
        let es_archivo = tipo_real(&p.origen) == Some(false);
        let ruta_temp = temporal.join(n);
        if let Err(e) = copiar_elemento(&p.origen, &ruta_temp) {
            limpiar_temporales(&temporales);
            return Err(format!("No se pudo preparar {}: {e}", p.origen.display()));
        }
        // Hyprland reciente solo lee Lua: un proyecto con `hyprland.conf` se traduce al vuelo.
        // Se respeta a quien aún usa `.conf`: su perfil de hardware está en ese formato.
        let sigue_con_conf =
            existe(&p.destino.join("hyprland.conf")) && !existe(&p.destino.join("hyprland.lua"));
        if n == "hypr" && !es_archivo && !sigue_con_conf && crate::hyprlang::hyprland_usa_lua() {
            let resolver = |rel: &Path| resolver_origen(plan, config, rel);
            if let Err(e) = crate::hyprlang::completar_carpeta(&ruta_temp, &resolver) {
                limpiar_temporales(&temporales);
                return Err(e);
            }
        }
        match calcular_hashes_entrada(&ruta_temp, &em.nombre, es_archivo) {
            Ok(h) => em.hashes_instalados = h,
            Err(e) => {
                limpiar_temporales(&temporales);
                return Err(format!("No se pudo verificar {}: {e}", p.origen.display()));
            }
        }
    }
    if let Err(e) = fs::create_dir(copia) {
        limpiar_temporales(&temporales);
        return Err(e.to_string());
    }
    if let Err(e) = fs::write(
        copia.join("destino.txt"),
        config.to_string_lossy().as_bytes(),
    ) {
        limpiar_temporales(&temporales);
        return Err(e.to_string());
    }
    let mut manifiesto = Manifiesto {
        version: VERSION_MANIFIESTO,
        fecha_utc: fecha_utc_iso8601(),
        destino: config.to_string_lossy().into_owned(),
        entradas: entradas_manifiesto,
    };
    if let Err(e) =
        escribir_manifiesto_json(&copia.join(ARCHIVO_MANIFIESTO_JSON_PENDIENTE), &manifiesto)
    {
        limpiar_temporales(&temporales);
        return Err(e);
    }
    let ruta_respaldo_entrada = |em: &EntradaManifiesto| -> PathBuf {
        if em.destino_dir.is_some() {
            copia.join(SUBDIR_COPIA_BIN).join(&em.nombre)
        } else {
            copia.join(&em.nombre)
        }
    };
    let mut completados = Vec::new();
    let mut movido_actual = None;
    let resultado = (|| -> Result<(), String> {
        for (i, p) in plan.pasos.iter().enumerate() {
            let padre = p.destino.parent().ok_or("destino sin padre")?;
            let n = p
                .destino
                .file_name()
                .ok_or_else(|| format!("Ruta de destino sin nombre: {}", p.destino.display()))?;
            let temporal = temporales
                .get(padre)
                .ok_or("No hay carpeta temporal para el destino")?;
            let es_archivo = tipo_real(&p.origen) == Some(false);
            if tipo_real(&temporal.join(n)) != tipo_real(&p.origen)
                || p.reemplaza != existe(&p.destino)
                || (p.reemplaza && tipo_real(&p.destino) != tipo_real(&p.origen))
            {
                return Err(format!(
                    "El destino u origen cambió: {}",
                    p.destino.display()
                ));
            }
            if p.reemplaza {
                let ruta_respaldo = ruta_respaldo_entrada(&manifiesto.entradas[i]);
                if let Some(p_resp) = ruta_respaldo.parent() {
                    fs::create_dir_all(p_resp).map_err(|e| {
                        format!("No se pudo preparar respaldo {}: {e}", p_resp.display())
                    })?;
                }
                fs::rename(&p.destino, &ruta_respaldo)
                    .map_err(|e| format!("No se pudo respaldar {}: {e}", p.destino.display()))?;
                movido_actual = Some(i);
                let em = &mut manifiesto.entradas[i];
                em.hashes_copia = calcular_hashes_entrada(&ruta_respaldo, &em.nombre, es_archivo)?;
            }
            fs::rename(temporal.join(n), &p.destino)
                .map_err(|e| format!("No se pudo activar {}: {e}", p.destino.display()))?;
            completados.push(i);
            movido_actual = None;
        }
        let pendiente = copia.join(ARCHIVO_MANIFIESTO_JSON_PENDIENTE);
        escribir_manifiesto_json(&pendiente, &manifiesto)?;
        fs::rename(&pendiente, copia.join(ARCHIVO_MANIFIESTO_JSON)).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let mut fallos = Vec::new();
        if let Some(i) = movido_actual {
            let p = &plan.pasos[i];
            let resp = ruta_respaldo_entrada(&manifiesto.entradas[i]);
            if let Err(x) = fs::rename(resp, &p.destino) {
                fallos.push(x.to_string());
            }
        }
        for i in completados.into_iter().rev() {
            let p = &plan.pasos[i];
            let (Some(padre), Some(n)) = (p.destino.parent(), p.destino.file_name()) else {
                continue;
            };
            if let Some(temporal) = temporales.get(padre) {
                if let Err(x) = fs::rename(&p.destino, temporal.join(n)) {
                    fallos.push(x.to_string());
                    continue;
                }
            }
            if p.reemplaza {
                let resp = ruta_respaldo_entrada(&manifiesto.entradas[i]);
                if let Err(x) = fs::rename(resp, &p.destino) {
                    fallos.push(x.to_string());
                }
            }
        }
        if fallos.is_empty() {
            limpiar_temporales(&temporales);
            return Err(format!("{e}. Se revirtieron los cambios."));
        }
        return Err(format!(
            "{e}. Reversión incompleta: {}. Conserva {}",
            fallos.join("; "),
            copia.display()
        ));
    }
    limpiar_temporales(&temporales);
    Ok(copia.to_path_buf())
}

/// Recalcula `hashes_instalados` en `manifiesto.json` tras modificar el destino (p. ej. al
/// inyectar el bloque de hardware) para mantener íntegra la verificación SHA-256.
pub fn actualizar_hashes_instalados(copia: &Path, config: &Path) -> Result<(), String> {
    let ruta_json = copia.join(ARCHIVO_MANIFIESTO_JSON);
    if !fs::symlink_metadata(&ruta_json).is_ok_and(|m| m.is_file()) {
        return Err("no existe manifiesto.json para actualizar".into());
    }
    let texto = fs::read_to_string(&ruta_json).map_err(|e| e.to_string())?;
    let mut m: Manifiesto =
        serde_json::from_str(&texto).map_err(|e| format!("Manifiesto JSON inválido: {e}"))?;
    for e in &mut m.entradas {
        let Some((es_archivo, _)) = validar_tipo(&e.tipo) else {
            return Err("tipo de entrada no válido en manifiesto".into());
        };
        if !nombre_seguro(&e.nombre) {
            return Err("nombre de entrada no válido en manifiesto".into());
        }
        let destino = match &e.destino_dir {
            Some(d) => {
                let dp = Path::new(d);
                if !dp.is_absolute() || !es_destino_alternativo(dp) {
                    return Err("destino alternativo no válido en manifiesto".into());
                }
                dp.join(&e.nombre)
            }
            None => config.join(&e.nombre),
        };
        e.hashes_instalados = calcular_hashes_entrada(&destino, &e.nombre, es_archivo)?;
    }
    let pendiente = copia.join(ARCHIVO_MANIFIESTO_JSON_PENDIENTE);
    escribir_manifiesto_json(&pendiente, &m)?;
    fs::rename(&pendiente, &ruta_json).map_err(|e| e.to_string())?;
    Ok(())
}

/// Aplica el plan, inyecta el perfil de hardware local en el destino instalado (nunca en la copia)
/// y actualiza `hashes_instalados` en `manifiesto.json`. Si falla la inyección, revierte la copia.
pub fn aplicar_con_hardware(
    plan: &Plan,
    copia: &Path,
    dir_hw: &Path,
) -> Result<(PathBuf, Option<crate::hardware::ResultadoInyeccion>), String> {
    let config = raiz_de_plan(plan).ok_or("plan vacío o sin destino")?;
    let copia_creada = aplicar(plan, copia)?;
    if crate::hardware::detectar_compositor(config).is_none() {
        return Ok((copia_creada, None));
    }
    let perfil = crate::hardware::detectar_compositor(config)
        .map(|c| dir_hw.join(crate::hardware::AdaptadorHardware::nombre_perfil(&c)));
    if !perfil.is_some_and(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file())) {
        return Ok((copia_creada, None));
    }
    let res = crate::hardware::inyectar_hardware(config, dir_hw)
        .and_then(|r| actualizar_hashes_instalados(&copia_creada, config).map(|()| r));
    match res {
        Ok(inyeccion) => Ok((copia_creada, Some(inyeccion))),
        Err(e) => {
            let _ = deshacer(&copia_creada, config);
            Err(format!("No se pudo inyectar hardware (se revirtió): {e}"))
        }
    }
}

/// Valida todo el manifiesto (JSON con SHA-256 o legado `manifiesto.txt`) antes de retirar
/// una carpeta. Conserva lo retirado dentro de la copia, en vez de borrarlo. Una copia restaurada
/// no se puede consumir dos veces.
pub fn deshacer(copia: &Path, config: &Path) -> Result<(), String> {
    let ruta_json = copia.join(ARCHIVO_MANIFIESTO_JSON);
    let es_json = fs::symlink_metadata(&ruta_json).is_ok_and(|m| m.is_file());
    type FilaRestauracion = (String, String, Option<PathBuf>);
    let (archivo_origen, archivo_restaurado, filas): (&str, &str, Vec<FilaRestauracion>) =
        if es_json {
            let texto = fs::read_to_string(&ruta_json)
                .map_err(|e| format!("No hay manifiesto completo: {e}"))?;
            let m: Manifiesto = serde_json::from_str(&texto)
                .map_err(|e| format!("Manifiesto JSON inválido: {e}"))?;
            if m.version != VERSION_MANIFIESTO {
                return Err(format!("Versión de manifiesto no soportada: {}", m.version));
            }
            if m.entradas.is_empty() {
                return Err("Manifiesto vacío".into());
            }
            let mut filas = Vec::new();
            let mut claves = std::collections::HashSet::new();
            for e in m.entradas {
                let Some((archivo, reemplazado)) = validar_tipo(&e.tipo) else {
                    return Err("manifiesto no válido".into());
                };
                let alt_dir = match &e.destino_dir {
                    Some(d) => {
                        let dp = PathBuf::from(d);
                        if !dp.is_absolute() || !es_destino_alternativo(&dp) {
                            return Err("manifiesto no válido".into());
                        }
                        if existe(&dp) && !dir_real(&dp) {
                            return Err("destino alternativo no es directorio real".into());
                        }
                        Some(dp)
                    }
                    None => None,
                };
                let archivo_permitido = plataforma::archivo_config(&e.nombre) || alt_dir.is_some();
                if (archivo && !archivo_permitido)
                    || !nombre_seguro(&e.nombre)
                    || !claves.insert((alt_dir.clone(), e.nombre.clone()))
                {
                    return Err("manifiesto no válido".into());
                }
                for (rel, h) in e.hashes_copia.iter().chain(e.hashes_instalados.iter()) {
                    if !ruta_relativa_segura(rel) || !hash_hex_valido(h) {
                        return Err(format!("Hash o ruta manipulada en manifiesto: {rel}"));
                    }
                }
                let destino = alt_dir.as_deref().unwrap_or(config).join(&e.nombre);
                if existe(&destino) && tipo_real(&destino) != Some(!archivo) {
                    return Err(format!("Copia o destino no válido: {}", e.nombre));
                }
                if reemplazado {
                    let respaldo = if alt_dir.is_some() {
                        copia.join(SUBDIR_COPIA_BIN).join(&e.nombre)
                    } else {
                        copia.join(&e.nombre)
                    };
                    if tipo_real(&respaldo) != Some(!archivo) {
                        return Err(format!("Copia o destino no válido: {}", e.nombre));
                    }
                    let actuales = calcular_hashes_entrada(&respaldo, &e.nombre, archivo)?;
                    if actuales != e.hashes_copia {
                        return Err(format!("Integridad SHA-256 fallida en copia: {}", e.nombre));
                    }
                }
                filas.push((e.tipo, e.nombre, alt_dir));
            }
            (
                ARCHIVO_MANIFIESTO_JSON,
                ARCHIVO_MANIFIESTO_JSON_RESTAURADO,
                filas,
            )
        } else {
            let ruta_txt = copia.join("manifiesto.txt");
            if fs::symlink_metadata(&ruta_txt).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err("Manifiesto enlace simbólico no permitido".into());
            }
            let texto = fs::read_to_string(&ruta_txt)
                .map_err(|e| format!("No hay manifiesto completo: {e}"))?;
            let mut filas = Vec::new();
            let mut nombres = std::collections::HashSet::new();
            for linea in texto.lines() {
                let (tipo, nombre) = linea.split_once(' ').ok_or("manifiesto mal formado")?;
                let Some((archivo, reemplazado)) = validar_tipo(tipo) else {
                    return Err("manifiesto no válido".into());
                };
                if (archivo && !plataforma::archivo_config(nombre))
                    || !nombre_seguro(nombre)
                    || !nombres.insert(nombre.to_string())
                {
                    return Err("manifiesto no válido".into());
                }
                let destino = config.join(nombre);
                if (existe(&destino) && tipo_real(&destino) != Some(!archivo))
                    || (reemplazado && tipo_real(&copia.join(nombre)) != Some(!archivo))
                {
                    return Err(format!("Copia o destino no válido: {nombre}"));
                }
                filas.push((tipo.to_string(), nombre.to_string(), None));
            }
            if filas.is_empty() {
                return Err("Manifiesto vacío".into());
            }
            ("manifiesto.txt", "manifiesto-restaurado.txt", filas)
        };

    let retirados = copia.join(".gea-retirados");
    fs::create_dir(&retirados).map_err(|e| format!("No se puede reservar restauración: {e}"))?;
    let mut cambios: Vec<(String, String, Option<PathBuf>, bool, bool)> = Vec::new();
    let resultado = (|| -> Result<(), String> {
        for (tipo, nombre, alt_dir) in filas {
            let destino = alt_dir.as_deref().unwrap_or(config).join(&nombre);
            let ruta_retiro = if alt_dir.is_some() {
                retirados.join(SUBDIR_COPIA_BIN).join(&nombre)
            } else {
                retirados.join(&nombre)
            };
            let ruta_resp = if alt_dir.is_some() {
                copia.join(SUBDIR_COPIA_BIN).join(&nombre)
            } else {
                copia.join(&nombre)
            };
            let activo = existe(&destino);
            if activo {
                if let Some(p_ret) = ruta_retiro.parent() {
                    fs::create_dir_all(p_ret).map_err(|e| e.to_string())?;
                }
                fs::rename(&destino, &ruta_retiro).map_err(|e| e.to_string())?;
            }
            let reemplazado = matches!(tipo.as_str(), "reemplazado" | "reemplazado-archivo");
            cambios.push((tipo, nombre.clone(), alt_dir, activo, false));
            if reemplazado {
                fs::rename(&ruta_resp, &destino).map_err(|e| e.to_string())?;
                if let Some(ultimo) = cambios.last_mut() {
                    ultimo.4 = true;
                }
            }
        }
        fs::rename(copia.join(archivo_origen), copia.join(archivo_restaurado))
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let mut fallos = Vec::new();
        for (_, n, alt_dir, activo, restaurado) in cambios.into_iter().rev() {
            let d = alt_dir.as_deref().unwrap_or(config).join(&n);
            let ruta_retiro = if alt_dir.is_some() {
                retirados.join(SUBDIR_COPIA_BIN).join(&n)
            } else {
                retirados.join(&n)
            };
            let ruta_resp = if alt_dir.is_some() {
                copia.join(SUBDIR_COPIA_BIN).join(&n)
            } else {
                copia.join(&n)
            };
            if restaurado {
                if let Err(x) = fs::rename(&d, &ruta_resp) {
                    fallos.push(x.to_string());
                    continue;
                }
            }
            if activo {
                if let Err(x) = fs::rename(&ruta_retiro, &d) {
                    fallos.push(x.to_string());
                }
            }
        }
        if fallos.is_empty() {
            let _ = fs::remove_dir(&retirados);
        }
        return Err(format!(
            "Restauración fallida: {e}. {}",
            if fallos.is_empty() {
                "Cambios revertidos".into()
            } else {
                format!("Reversión incompleta: {}", fallos.join("; "))
            }
        ));
    }
    Ok(())
}

/// Resultado reactivo del modal «Aplicar selección» en Mi biblioteca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoAplicacion {
    pub puede_aplicar: bool,
    pub motivo: Option<String>,
    pub resumen: String,
    pub deps_en_seleccion: Vec<String>,
}

/// Evalúa si el botón «Aplicar selección» debe habilitarse y redacta el aviso exacto.
///
/// Las sesiones/motores faltantes (ej. `Niri`) se tratan como advertencia y no bloquean
/// la instalación de carpetas independientes (temas, scripts, atajos, etc.).
pub fn evaluar_aplicacion(
    seleccionados: &[(String, bool)],
    total: usize,
    acepta_confirmacion: bool,
    faltantes: &[&str],
) -> EstadoAplicacion {
    let n = seleccionados.len();
    let reemplazan = seleccionados.iter().filter(|(_, r)| *r).count();
    let nuevos = n.saturating_sub(reemplazan);
    let resumen = if total == 0 {
        "No hay elementos instalables en este perfil.".to_string()
    } else {
        format!("{n} de {total} seleccionados · {nuevos} nuevo(s) · {reemplazan} reemplaza(n)")
    };

    let deps_en_seleccion: Vec<String> = faltantes
        .iter()
        .filter(|dep| {
            let d = dep.to_ascii_lowercase();
            seleccionados.iter().any(|(nombre, _)| {
                let nom = nombre.to_ascii_lowercase();
                nom == d || nom.contains(&d) || d.contains(&nom)
            })
        })
        .map(|s| (*s).to_string())
        .collect();

    let (puede_aplicar, motivo) = if total == 0 {
        (
            false,
            Some("No hay carpetas o archivos aplicables en este perfil.".to_string()),
        )
    } else if n == 0 && !acepta_confirmacion {
        (
            false,
            Some("Selecciona al menos un elemento y marca la casilla de confirmación.".to_string()),
        )
    } else if n == 0 {
        (
            false,
            Some("Selecciona al menos un elemento para aplicar.".to_string()),
        )
    } else if !acepta_confirmacion {
        (
            false,
            Some("Marca la casilla de confirmación de seguridad para aplicar.".to_string()),
        )
    } else {
        (true, None)
    };

    EstadoAplicacion {
        puede_aplicar,
        motivo,
        resumen,
        deps_en_seleccion,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gea-prueba-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn repo_sway(base: &Path) -> PathBuf {
        let repo = base.join("repo");
        fs::create_dir_all(repo.join(".config/sway")).unwrap();
        fs::write(repo.join(".config/sway/config"), "nuevo").unwrap();
        fs::create_dir_all(repo.join(".config/waybar")).unwrap();
        fs::write(repo.join(".config/waybar/config"), "barra").unwrap();
        fs::create_dir_all(repo.join(".config/.git")).unwrap();
        repo
    }

    #[test]
    fn un_destino_cambiado_no_se_sobrescribe() {
        let base = tmp("stale");
        let repo = repo_sway(&base);
        let cfg = base.join("cfg");
        let plan = planificar(&repo, &cfg).unwrap();
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), "posterior").unwrap();
        assert!(aplicar(&plan, &base.join("backup")).is_err());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "posterior"
        );
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn manifiesto_malicioso_no_retira_carpetas() {
        let base = tmp("malicioso");
        let cfg = base.join("cfg");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        let copia = base.join("backup");
        fs::create_dir_all(&copia).unwrap();
        fs::write(copia.join("manifiesto.txt"), "nuevo sway\nnuevo ../fuera\n").unwrap();
        assert!(deshacer(&copia, &cfg).is_err());
        assert!(cfg.join("sway").exists());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn copia_existente_no_se_reutiliza() {
        let base = tmp("copia-existente");
        let repo = repo_sway(&base);
        let cfg = base.join("cfg");
        let plan = planificar(&repo, &cfg).unwrap();
        let copia = base.join("copia");
        fs::create_dir(&copia).unwrap();
        fs::write(copia.join("intocable"), "original").unwrap();
        assert!(aplicar(&plan, &copia).is_err());
        assert!(!cfg.join("sway").exists());
        assert_eq!(
            fs::read_to_string(copia.join("intocable")).unwrap(),
            "original"
        );
        fs::remove_dir_all(base).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn destino_enlace_no_se_sigue() {
        let base = tmp("destino-enlace");
        let repo = repo_sway(&base);
        let cfg = base.join("cfg");
        fs::create_dir_all(&cfg).unwrap();
        let fuera = base.join("fuera");
        fs::create_dir_all(&fuera).unwrap();
        fs::write(fuera.join("config"), "fuera").unwrap();
        std::os::unix::fs::symlink(&fuera, cfg.join("sway")).unwrap();
        let plan = planificar(&repo, &cfg).unwrap();
        assert!(aplicar(&plan, &base.join("backup")).is_err());
        assert_eq!(fs::read_to_string(fuera.join("config")).unwrap(), "fuera");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn perfil_generico_no_copia_sin_eleccion() {
        let base = tmp("generico");
        let raiz = base.join("repo/perfil/.config");
        fs::create_dir_all(raiz.join("programa-nuevo")).unwrap();
        fs::create_dir_all(raiz.join("sddm")).unwrap();
        let destino = base.join("config");
        let mut plan = planificar(&base.join("repo"), &destino).unwrap();
        assert!(plan.pasos.is_empty());
        assert_eq!(plan.dudosas, vec!["programa-nuevo"]);
        assert_eq!(plan.de_sistema, vec!["sddm"]);
        incluir(
            &mut plan,
            &["programa-nuevo".into(), "sddm".into()],
            &destino,
        );
        assert_eq!(plan.pasos.len(), 1);
        assert_eq!(plan.pasos[0].destino, destino.join("programa-nuevo"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn perfil_generico_ambiguo_no_elige_solo() {
        let base = tmp("ambiguo");
        fs::create_dir_all(base.join("repo/uno/.config")).unwrap();
        fs::create_dir_all(base.join("repo/dos/.config")).unwrap();
        assert!(planificar(&base.join("repo"), &base.join("destino")).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn planifica_sway_sin_tocar_nada() {
        let base = tmp("plan");
        let repo = repo_sway(&base);
        let cfg = base.join("home-config");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        let plan = planificar(&repo, &cfg).unwrap();
        assert_eq!(plan.plataformas[0].nombre, "Sway");
        let nombres: Vec<_> = plan
            .pasos
            .iter()
            .map(|p| p.destino.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(nombres, vec!["sway", "waybar"]);
        assert!(plan.pasos[0].reemplaza && !plan.pasos[1].reemplaza);
        assert!(!cfg.join("waybar").exists(), "planificar no debe copiar");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn sin_carpeta_config_solo_instala_la_plataforma() {
        let base = tmp("raiz");
        let repo = base.join("repo");
        fs::create_dir_all(repo.join("sway")).unwrap();
        fs::write(repo.join("sway/config"), "x").unwrap();
        fs::create_dir_all(repo.join("go")).unwrap();
        let plan = planificar(&repo, &base.join("cfg")).unwrap();
        let nombres: Vec<_> = plan
            .pasos
            .iter()
            .map(|p| p.destino.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(nombres, vec!["sway"]);
        assert_eq!(plan.dudosas, vec!["go".to_string()]);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn incluir_añade_solo_la_carpeta_elegida() {
        let base = tmp("incluir");
        let repo = base.join("repo");
        fs::create_dir_all(repo.join("sway")).unwrap();
        fs::write(repo.join("sway/config"), "x").unwrap();
        fs::create_dir_all(repo.join("waybar")).unwrap();
        fs::create_dir_all(repo.join("go")).unwrap();
        let cfg = base.join("cfg");
        let mut plan = planificar(&repo, &cfg).unwrap();
        incluir(&mut plan, &["waybar".to_string()], &cfg);
        let nombres: Vec<_> = plan
            .pasos
            .iter()
            .map(|p| p.destino.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(nombres, vec!["sway", "waybar"]);
        assert_eq!(plan.dudosas, vec!["go".to_string()]);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn pantalla_de_inicio_nunca_se_instala_sola() {
        let base = tmp("greet");
        let repo = base.join("repo");
        fs::create_dir_all(repo.join("sway")).unwrap();
        fs::write(repo.join("sway/config"), "x").unwrap();
        fs::create_dir_all(repo.join("greetd")).unwrap();
        let plan = planificar(&repo, &base.join("cfg")).unwrap();
        assert_eq!(plan.de_sistema, vec!["greetd".to_string()]);
        assert!(plan
            .pasos
            .iter()
            .all(|p| p.destino.file_name().unwrap().to_str() != Some("greetd")));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn sin_ayudante_polkit_no_cambia_nada() {
        if !Path::new("/usr/lib/gea/gea-aplicar-pantalla-inicio").exists() {
            assert!(aplicar_pantalla_inicio(Path::new("/tmp")).is_err());
        }
    }

    #[test]
    fn aplicar_guarda_copia_y_deshacer_restaura() {
        let base = tmp("aplicar");
        let repo = repo_sway(&base);
        let cfg = base.join("home-config");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), "viejo").unwrap();
        let plan = planificar(&repo, &cfg).unwrap();
        let copia = base.join("copia");
        aplicar(&plan, &copia).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "nuevo"
        );
        assert_eq!(
            fs::read_to_string(copia.join("sway/config")).unwrap(),
            "viejo"
        );
        deshacer(&copia, &cfg).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "viejo"
        );
        assert!(!cfg.join("waybar").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn shell_de_quickshell_sin_compositor_se_puede_instalar() {
        let base = tmp("qs");
        let repo = base.join("repo");
        fs::create_dir_all(repo.join(".config/quickshell")).unwrap();
        fs::write(repo.join(".config/quickshell/shell.qml"), "x").unwrap();
        let cfg = base.join("cfg");
        let plan = planificar(&repo, &cfg).unwrap();
        assert!(plan.plataformas.is_empty());
        assert_eq!(plan.motores.len(), 1);
        assert_eq!(plan.motores[0].nombre, "Quickshell");
        assert_eq!(plan.pasos.len(), 1);
        assert_eq!(plan.pasos[0].destino, cfg.join("quickshell"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn sin_plataforma_conocida_da_error() {
        let base = tmp("vacio");
        assert!(planificar(&base, &base.join("cfg")).is_err());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn archivos_sueltos_plasma_wayfire_copia_y_restauracion() {
        let b = tmp("archivos-rc");
        let repo = b.join("repo");
        let cfg = b.join("cfg");
        let copia = b.join("copia");
        fs::create_dir_all(repo.join(".config")).unwrap();
        fs::create_dir_all(&cfg).unwrap();
        fs::write(repo.join(".config/kwinrc"), "nuevo").unwrap();
        fs::write(repo.join(".config/wayfire.ini"), "nuevo wayfire").unwrap();
        fs::write(cfg.join("kwinrc"), "viejo").unwrap();
        let p = planificar(&repo, &cfg).unwrap();
        assert_eq!(p.pasos.len(), 2);
        aplicar(&p, &copia).unwrap();
        assert_eq!(fs::read_to_string(cfg.join("kwinrc")).unwrap(), "nuevo");
        deshacer(&copia, &cfg).unwrap();
        assert_eq!(fs::read_to_string(cfg.join("kwinrc")).unwrap(), "viejo");
        assert!(!cfg.join("wayfire.ini").exists());
        fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn manifiesto_json_incluye_fecha_destino_y_sha256_y_restaura() {
        let base = tmp("json-sha");
        let repo = repo_sway(&base);
        let cfg = base.join("cfg");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), "viejo").unwrap();
        let plan = planificar(&repo, &cfg).unwrap();
        let copia = base.join("copia");
        aplicar(&plan, &copia).unwrap();

        assert!(es_copia_valida(&copia));
        assert_eq!(destino_copia(&copia).as_deref(), Some(cfg.as_path()));
        let texto = fs::read_to_string(copia.join(ARCHIVO_MANIFIESTO_JSON)).unwrap();
        let m: Manifiesto = serde_json::from_str(&texto).unwrap();
        assert_eq!(m.version, VERSION_MANIFIESTO);
        assert!(m.fecha_utc.ends_with('Z') && m.fecha_utc.len() == 20);
        assert_eq!(m.destino, cfg.to_string_lossy());
        let sway = m.entradas.iter().find(|e| e.nombre == "sway").unwrap();
        assert_eq!(
            sway.hashes_copia.get("config").map(String::as_str),
            Some(sha256::sha256_bytes(b"viejo").as_str())
        );
        assert_eq!(
            sway.hashes_instalados.get("config").map(String::as_str),
            Some(sha256::sha256_bytes(b"nuevo").as_str())
        );

        deshacer(&copia, &cfg).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "viejo"
        );
        assert!(!cfg.join("waybar").exists());
        assert!(!es_copia_valida(&copia));
        assert!(copia.join(ARCHIVO_MANIFIESTO_JSON_RESTAURADO).is_file());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn manifiesto_json_rechaza_hash_alterado_o_ruta_manipulada() {
        let base = tmp("json-manipulado");
        let repo = repo_sway(&base);
        let cfg = base.join("cfg");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), "viejo").unwrap();
        let plan = planificar(&repo, &cfg).unwrap();
        let copia = base.join("copia");
        aplicar(&plan, &copia).unwrap();

        // Alterar un archivo de la copia rompe la verificación SHA-256 sin tocar cfg.
        fs::write(copia.join("sway/config"), "adulterado").unwrap();
        assert!(deshacer(&copia, &cfg).is_err());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "nuevo"
        );

        // Restaurar el contenido pero manipular una ruta relativa en el manifiesto.
        fs::write(copia.join("sway/config"), "viejo").unwrap();
        let ruta_m = copia.join(ARCHIVO_MANIFIESTO_JSON);
        let mut m: Manifiesto =
            serde_json::from_str(&fs::read_to_string(&ruta_m).unwrap()).unwrap();
        m.entradas[0]
            .hashes_copia
            .insert("../escape".into(), sha256::sha256_bytes(b"x"));
        escribir_manifiesto_json(&ruta_m, &m).unwrap();
        assert!(deshacer(&copia, &cfg).is_err());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "nuevo"
        );

        // Manipular nombre de entrada con path traversal.
        m.entradas[0].hashes_copia.remove("../escape");
        m.entradas[0].nombre = "../fuera".into();
        escribir_manifiesto_json(&ruta_m, &m).unwrap();
        assert!(deshacer(&copia, &cfg).is_err());
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "nuevo"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn compatibilidad_con_manifiesto_txt_legado() {
        let base = tmp("txt-legado");
        let cfg = base.join("cfg");
        let copia = base.join("copia");
        fs::create_dir_all(cfg.join("sway")).unwrap();
        fs::write(cfg.join("sway/config"), "nuevo").unwrap();
        fs::create_dir_all(copia.join("sway")).unwrap();
        fs::write(copia.join("sway/config"), "viejo").unwrap();
        fs::write(copia.join("manifiesto.txt"), "reemplazado sway\n").unwrap();
        fs::write(copia.join("destino.txt"), cfg.to_string_lossy().as_bytes()).unwrap();

        assert!(es_copia_valida(&copia));
        assert_eq!(destino_copia(&copia).as_deref(), Some(cfg.as_path()));
        deshacer(&copia, &cfg).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("sway/config")).unwrap(),
            "viejo"
        );
        assert!(copia.join("manifiesto-restaurado.txt").is_file());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn respeta_los_enlaces_del_usuario_y_detecta_si_cambian() {
        let base = tmp("enlaces");
        let (repo, cfg) = (base.join("repo"), base.join("cfg"));
        fs::create_dir_all(repo.join(".config/hypr")).unwrap();
        fs::write(repo.join(".config/hypr/hyprland.lua"), "-- tema\n").unwrap();
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(cfg.join("hypr/hyprland.lua"), "-- mio\n").unwrap();
        let fuera = base.join("fuera.lua");
        fs::write(&fuera, "-- shell\n").unwrap();
        std::os::unix::fs::symlink(&fuera, cfg.join("hypr/shell.lua")).unwrap();

        for manipular in [false, true] {
            let copia = base.join(format!("copia-{manipular}"));
            let plan = planificar(&repo, &cfg).unwrap();
            aplicar(&plan, &copia).unwrap();
            assert!(!existe(&cfg.join("hypr/shell.lua")));
            if manipular {
                let e = copia.join("hypr/shell.lua");
                fs::remove_file(&e).unwrap();
                std::os::unix::fs::symlink("/etc/passwd", &e).unwrap();
                assert!(deshacer(&copia, &cfg).is_err());
            } else {
                deshacer(&copia, &cfg).unwrap();
                assert_eq!(fs::read_link(cfg.join("hypr/shell.lua")).unwrap(), fuera);
            }
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ciclo_aplicar_con_hardware_actualiza_sha256_y_deshacer_restaura_limpio() {
        let base = tmp("hw-ciclo");
        let repo = base.join("repo");
        let cfg = base.join("cfg");
        let hw = base.join("hw");
        let copia = base.join("copia");

        fs::create_dir_all(repo.join(".config/hypr")).unwrap();
        fs::write(
            repo.join(".config/hypr/hyprland.conf"),
            "monitor = eDP-1,1920x1080@60,0x0,1\ngeneral { gaps_in = 6 }\n",
        )
        .unwrap();
        fs::create_dir_all(cfg.join("hypr")).unwrap();
        fs::write(
            cfg.join("hypr/hyprland.conf"),
            "monitor = DP-1,2560x1440@165,0x0,1\nenv = XCURSOR_SIZE,24\n",
        )
        .unwrap();

        // Captura previa del hardware real (en dir temporal).
        crate::hardware::capturar_hardware(&cfg, &hw, false).unwrap();

        let plan = planificar(&repo, &cfg).unwrap();
        let (_, iny) = aplicar_con_hardware(&plan, &copia, &hw).unwrap();
        let iny = iny.expect("debe inyectar perfil Hyprland");
        assert_eq!(iny.monitores_comentados, 1);

        // La copia de seguridad NO se altera con bloques de hardware ni [gea-disabled].
        let respaldo = fs::read_to_string(copia.join("hypr/hyprland.conf")).unwrap();
        assert_eq!(
            respaldo,
            "monitor = DP-1,2560x1440@165,0x0,1\nenv = XCURSOR_SIZE,24\n"
        );
        assert!(!respaldo.contains("GEA HARDWARE START"));

        // El destino sí tiene el monitor ajeno comentado y el bloque de hardware.
        let instalado = fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap();
        assert!(instalado.contains("# [gea-disabled] monitor = eDP-1,1920x1080@60,0x0,1"));
        assert!(instalado.contains(crate::hardware::MARCA_INICIO_CONF));

        // hashes_instalados coincide con el archivo final tras inyectar hardware.
        let m: Manifiesto =
            serde_json::from_str(&fs::read_to_string(copia.join(ARCHIVO_MANIFIESTO_JSON)).unwrap())
                .unwrap();
        let esperado = sha256::sha256_bytes(instalado.as_bytes());
        assert_eq!(
            m.entradas[0]
                .hashes_instalados
                .get("hyprland.conf")
                .map(String::as_str),
            Some(esperado.as_str())
        );

        // deshacer valida SHA-256 de la copia y restaura el archivo original intacto.
        deshacer(&copia, &cfg).unwrap();
        assert_eq!(
            fs::read_to_string(cfg.join("hypr/hyprland.conf")).unwrap(),
            respaldo
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn evaluar_aplicacion_no_bloquea_por_dependencia_opcional_y_explica_que_falta() {
        let e0 = evaluar_aplicacion(&[], 3, false, &["Niri"]);
        assert!(!e0.puede_aplicar);
        assert!(e0
            .motivo
            .as_deref()
            .unwrap()
            .contains("al menos un elemento"));
        assert!(e0.motivo.as_deref().unwrap().contains("confirmación"));

        let sel = vec![("theme".to_string(), false), ("bin".to_string(), true)];
        let e1 = evaluar_aplicacion(&sel, 3, false, &["Niri"]);
        assert!(!e1.puede_aplicar);
        assert!(e1.motivo.as_deref().unwrap().contains("confirmación"));
        assert!(e1.deps_en_seleccion.is_empty());
        assert_eq!(
            e1.resumen,
            "2 de 3 seleccionados · 1 nuevo(s) · 1 reemplaza(n)"
        );

        let e2 = evaluar_aplicacion(&sel, 3, true, &["Niri"]);
        assert!(e2.puede_aplicar);
        assert!(e2.motivo.is_none());

        let sel_niri = vec![("niri".to_string(), false)];
        let e3 = evaluar_aplicacion(&sel_niri, 3, true, &["Niri"]);
        assert!(e3.puede_aplicar);
        assert_eq!(e3.deps_en_seleccion, vec!["Niri"]);

        let e4 = evaluar_aplicacion(&[], 3, true, &[]);
        assert!(!e4.puede_aplicar);
        assert!(e4
            .motivo
            .as_deref()
            .unwrap()
            .contains("Selecciona al menos"));
    }

    #[test]
    fn planifica_y_aplica_shell_qml_en_config_quickshell() {
        let base =
            std::env::temp_dir().join(format!("gea-shell-qml-alterno-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let repo = base.join("autor-alpora");
        let destino_cfg = base.join("config");
        let copia = base.join("copia-1");
        fs::create_dir_all(repo.join("shell")).unwrap();
        fs::create_dir_all(&destino_cfg).unwrap();
        fs::write(repo.join("shell/shell.qml"), "import Quickshell\n").unwrap();

        let plan = planificar(&repo, &destino_cfg).unwrap();
        assert_eq!(plan.pasos.len(), 1);
        assert_eq!(
            plan.pasos[0].destino,
            destino_cfg.join("quickshell").join("autor-alpora")
        );
        aplicar(&plan, &copia).unwrap();
        assert!(destino_cfg
            .join("quickshell/autor-alpora/shell.qml")
            .is_file());
        deshacer(&copia, &destino_cfg.join("quickshell")).unwrap();
        assert!(!destino_cfg.join("quickshell/autor-alpora").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn config_en_raiz_mapea_subcarpetas_sin_anidar_config() {
        let base = tmp("config-sin-anidar");
        let repo = base.join("repo");
        let destino_cfg = base.join(".config");
        fs::create_dir_all(repo.join("config/hypr")).unwrap();
        fs::write(repo.join("config/hypr/hyprland.conf"), "general {}\n").unwrap();
        fs::create_dir_all(repo.join("config/waybar")).unwrap();
        fs::write(repo.join("config/waybar/config"), "{}\n").unwrap();
        fs::create_dir_all(repo.join("config/systemd/user")).unwrap();
        fs::write(repo.join("config/systemd/user/demo.service"), "[Unit]\n").unwrap();
        fs::create_dir_all(repo.join("config/autostart")).unwrap();
        fs::write(
            repo.join("config/autostart/app.desktop"),
            "[Desktop Entry]\n",
        )
        .unwrap();

        let plan = planificar(&repo, &destino_cfg).unwrap();
        let destinos: Vec<_> = plan.pasos.iter().map(|p| p.destino.clone()).collect();
        assert!(destinos.contains(&destino_cfg.join("hypr")));
        assert!(destinos.contains(&destino_cfg.join("waybar")));
        assert!(destinos.contains(&destino_cfg.join("systemd")));
        assert!(destinos.contains(&destino_cfg.join("autostart")));
        assert!(!destinos.contains(&destino_cfg.join("config")));
        assert!(plan.dudosas.is_empty());

        // También cuando el compositor está en la raíz junto a `config/`.
        let base2 = tmp("config-junto-a-hypr");
        let repo2 = base2.join("repo");
        let cfg2 = base2.join(".config");
        fs::create_dir_all(repo2.join("hypr")).unwrap();
        fs::write(repo2.join("hypr/hyprland.conf"), "general {}\n").unwrap();
        fs::create_dir_all(repo2.join("config/kitty")).unwrap();
        fs::write(repo2.join("config/kitty/kitty.conf"), "font_size 11\n").unwrap();
        let plan2 = planificar(&repo2, &cfg2).unwrap();
        let destinos2: Vec<_> = plan2.pasos.iter().map(|p| p.destino.clone()).collect();
        assert!(destinos2.contains(&cfg2.join("hypr")));
        assert!(destinos2.contains(&cfg2.join("kitty")));
        assert!(!destinos2.contains(&cfg2.join("config")));

        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&base2);
    }

    #[test]
    fn bin_en_raiz_mapea_a_local_bin_y_revierte_con_sha256() {
        let base = tmp("bin-local");
        let repo = base.join("repo");
        let destino_cfg = base.join(".config");
        let local_bin = base.join(".local/bin");
        let copia = base.join("copia-bin");

        fs::create_dir_all(repo.join(".config/sway")).unwrap();
        fs::write(repo.join(".config/sway/config"), "sway-nuevo").unwrap();
        fs::create_dir_all(repo.join("bin")).unwrap();
        fs::write(repo.join("bin/mi-script"), "#!/bin/sh\necho nuevo\n").unwrap();
        fs::write(repo.join("bin/otro"), "#!/bin/sh\necho otro\n").unwrap();

        fs::create_dir_all(&destino_cfg).unwrap();
        fs::create_dir_all(&local_bin).unwrap();
        fs::write(local_bin.join("mi-script"), "#!/bin/sh\necho viejo\n").unwrap();
        fs::write(local_bin.join("intocable"), "conservar").unwrap();

        let plan = planificar(&repo, &destino_cfg).unwrap();
        let destinos: Vec<_> = plan.pasos.iter().map(|p| p.destino.clone()).collect();
        assert!(destinos.contains(&destino_cfg.join("sway")));
        assert!(destinos.contains(&local_bin.join("mi-script")));
        assert!(destinos.contains(&local_bin.join("otro")));
        assert!(!destinos.contains(&destino_cfg.join("bin")));
        assert!(!destinos.contains(&local_bin));

        aplicar(&plan, &copia).unwrap();
        assert_eq!(
            fs::read_to_string(local_bin.join("mi-script")).unwrap(),
            "#!/bin/sh\necho nuevo\n"
        );
        assert!(local_bin.join("otro").is_file());
        assert_eq!(
            fs::read_to_string(local_bin.join("intocable")).unwrap(),
            "conservar"
        );

        deshacer(&copia, &destino_cfg).unwrap();
        assert_eq!(
            fs::read_to_string(local_bin.join("mi-script")).unwrap(),
            "#!/bin/sh\necho viejo\n"
        );
        assert!(!local_bin.join("otro").exists());
        assert!(!destino_cfg.join("sway").exists());
        assert_eq!(
            fs::read_to_string(local_bin.join("intocable")).unwrap(),
            "conservar"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn seleccion_inicial_desmarca_sensibles_y_dependencias_faltantes() {
        assert!(es_carpeta_sensible("systemd"));
        assert!(es_carpeta_sensible("AUTOSTART"));
        assert!(!es_carpeta_sensible("waybar"));

        let faltantes = ["Niri", "KDE Plasma"];
        assert!(!seleccionado_por_defecto("systemd", &[]));
        assert!(!seleccionado_por_defecto("autostart", &[]));
        assert!(!seleccionado_por_defecto("niri", &faltantes));
        assert!(!seleccionado_por_defecto("kwin", &faltantes));
        assert!(!seleccionado_por_defecto("kwinrc", &faltantes));
        assert!(seleccionado_por_defecto("hypr", &faltantes));
        assert!(seleccionado_por_defecto("waybar", &faltantes));
        assert!(seleccionado_por_defecto("niri", &[]));
    }

    #[test]
    fn instala_y_deshace_un_shell_junto_a_su_hyprland() {
        let d = std::env::temp_dir().join(format!("gea-shell-hypr-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let config = d.join(".config");
        for (r, t) in [
            (".config/hypr/hyprlock.conf", "viejo"),
            (".config/quickshell/otro/shell.qml", "ajeno"),
            ("repo/shell/shell.qml", "tema"),
            ("repo/hypr/hyprlock.conf", "nuevo"),
        ] {
            fs::create_dir_all(d.join(r).parent().unwrap()).unwrap();
            fs::write(d.join(r), t).unwrap();
        }
        let plan = Plan {
            raiz_config: d.join("repo"),
            pasos: vec![
                Paso {
                    origen: d.join("repo/shell"),
                    destino: config.join("quickshell/tema"),
                    reemplaza: false,
                },
                Paso {
                    origen: d.join("repo/hypr"),
                    destino: config.join("hypr"),
                    reemplaza: true,
                },
            ],
            plataformas: vec![],
            sesiones_faltan: vec![],
            dudosas: vec![],
            de_sistema: vec![],
            motores: vec![],
            motores_faltan: vec![],
        };
        let copia = aplicar(&plan, &d.join("copias/c")).unwrap();
        assert!(config.join("quickshell/tema/shell.qml").is_file());
        assert_eq!(
            fs::read_to_string(config.join("hypr/hyprlock.conf")).unwrap(),
            "nuevo"
        );
        let destino = destino_copia(&copia).unwrap();
        assert_eq!(destino, config);
        actualizar_hashes_instalados(&copia, &destino).unwrap();
        deshacer(&copia, &destino).unwrap();
        assert!(!config.join("quickshell/tema").exists());
        assert!(config.join("quickshell/otro/shell.qml").is_file());
        assert_eq!(
            fs::read_to_string(config.join("hypr/hyprlock.conf")).unwrap(),
            "viejo"
        );
        fs::remove_dir_all(&d).unwrap();
    }
}
