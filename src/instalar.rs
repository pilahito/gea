//! Instalar los dotfiles de un repositorio en cualquier plataforma (Hyprland, Sway, Niri, i3…).
//!
//! No traduce nada entre compositores: copia las carpetas del propio repositorio a
//! `~/.config`, haciendo antes copia de lo que ya existe. Por defecto solo SIMULA.

use crate::motor;
use crate::plataforma::{self, Detectada};
use std::fs;
use std::path::{Path, PathBuf};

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
        0 => Err("formato desconocido: falta una raíz .config o un motor reconocido".into()),
        _ => Err("hay varias raíces .config: analiza una carpeta de perfil por separado".into()),
    }
}

/// La raíz reconocida contiene un compositor o motor; la genérica solo lista
/// candidatos que el usuario deberá incluir explícitamente, sin aplicar nada por defecto.
pub fn planificar(repo: &Path, destino_config: &Path) -> Result<Plan, String> {
    if crate::componentes::es_chezmoi(repo) {return Err("Repositorio Chezmoi: requiere materializar y revisar las plantillas antes de copiar. Gea no ejecuta sus scripts automáticamente.".into());}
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
    let con_config = raiz_config
        .file_name()
        .map(|n| n == ".config")
        .unwrap_or(false);
    let mut entradas: Vec<_> = fs::read_dir(&raiz_config)
        .map_err(|e| format!("no se pudo leer {}: {e}", raiz_config.display()))?
        .filter_map(Result::ok)
        .filter(|e|e.file_type().is_ok_and(|t|t.is_dir()||(t.is_file()&&e.file_name().to_str().is_some_and(plataforma::archivo_config))))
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
        if principal.is_none()
            || (!con_config
                && Some(nombre.as_os_str()) != principal.as_ref().and_then(|p| p.file_name()))
        {
            dudosas.push(n.to_string());
            continue;
        }
        let destino = destino_config.join(&nombre);
        pasos.push(Paso {
            origen: e.path(),
            reemplaza: destino.exists(),
            destino,
        });
    }

    let mut sesiones_faltan = Vec::new();
    for d in &plataformas {
        if !plataforma::sesion_instalada(d.nombre) && !sesiones_faltan.contains(&d.nombre) {
            sesiones_faltan.push(d.nombre);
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
    for n in nombres {
        if let Some(pos) = plan.dudosas.iter().position(|d| d == n) {
            plan.dudosas.remove(pos);
            let origen = plan.raiz_config.join(n);
            if tipo_real(&origen).is_none() || (tipo_real(&origen)==Some(false)&&!plataforma::archivo_config(n)){continue;}
            let destino = destino_config.join(n);
            plan.pasos.push(Paso {
                origen,
                reemplaza: destino.exists(),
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
        && !n.contains(['/', '\\', '\n', '\r'])
        && !SISTEMA.contains(&n)
        && !IGNORAR.contains(&n)
        && !n.starts_with(".gea-")
        && !matches!(n,"destino.txt"|"manifiesto.txt"|"manifiesto-pendiente.txt"|"manifiesto-restaurado.txt")
}
fn existe(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}
fn tipo_real(p:&Path)->Option<bool>{
    let m=fs::symlink_metadata(p).ok()?;
    if m.is_dir(){Some(true)}else if m.is_file(){Some(false)}else{None}
}
fn dir_real(p:&Path)->bool{tipo_real(p)==Some(true)}
fn copiar_elemento(origen:&Path,destino:&Path)->std::io::Result<()>{
    match tipo_real(origen){
        Some(true)=>copiar_dir(origen,destino),
        Some(false)=>fs::copy(origen,destino).map(|_|()),
        None=>Err(std::io::Error::other("Origen no válido")),
    }
}

/// Prepara todos los archivos antes de mover una configuración activa. Si falla el cambio,
/// retrocede los movimientos completados. La copia debe ser una carpeta nueva.
pub fn aplicar(plan: &Plan, copia: &Path) -> Result<PathBuf, String> {
    if plan.pasos.is_empty() {
        return Err("No has seleccionado carpetas".into());
    }
    let config = plan.pasos[0].destino.parent().ok_or("destino sin padre")?;
    let mut nombres = std::collections::HashSet::new();
    let mut lineas = String::new();
    for p in &plan.pasos {
        let n = p
            .destino
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("nombre inválido")?;
        if p.destino.parent() != Some(config)
            || !nombre_seguro(n)
            || !nombres.insert(n)
            || tipo_real(&p.origen).is_none()
            || (tipo_real(&p.origen)==Some(false)&&!plataforma::archivo_config(n))
        {
            return Err(format!("Plan inválido: {}", p.destino.display()));
        }
        if p.reemplaza != existe(&p.destino) || (p.reemplaza && tipo_real(&p.destino)!=tipo_real(&p.origen)) {
            return Err(format!(
                "Destino cambiado o no es directorio real: {}. Revisa de nuevo el plan.",
                p.destino.display()
            ));
        }
        lineas.push_str(&format!(
            "{} {n}\n",
            match (p.reemplaza,tipo_real(&p.origen)){
                (true,Some(false))=>"reemplazado-archivo",(false,Some(false))=>"nuevo-archivo",
                (true,_)=>"reemplazado",(false,_)=>"nuevo",
            }
        ));
    }
    if existe(config)&&!dir_real(config){return Err("Destino raíz no es un directorio real".into());}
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
    let temporal = config.join(format!(".gea-transaccion-{}-{sello}", std::process::id()));
    fs::create_dir(&temporal).map_err(|e| e.to_string())?;
    // La preparación no toca los destinos reales.
    for p in &plan.pasos {
        let n = p.destino.file_name().unwrap();
        if let Err(e) = copiar_elemento(&p.origen, &temporal.join(n)) {
            let _ = fs::remove_dir_all(&temporal);
            return Err(format!("No se pudo preparar {}: {e}", p.origen.display()));
        }
    }
    if let Err(e) = fs::create_dir(copia) {
        let _ = fs::remove_dir_all(&temporal);
        return Err(e.to_string());
    }
    if let Err(e) = fs::write(
        copia.join("destino.txt"),
        config.to_string_lossy().as_bytes(),
    ) {
        let _ = fs::remove_dir_all(&temporal);
        return Err(e.to_string());
    }
    if let Err(e) = fs::write(copia.join("manifiesto-pendiente.txt"), &lineas) {
        let _ = fs::remove_dir_all(&temporal);
        return Err(e.to_string());
    }
    let mut completados = Vec::new();
    let mut movido_actual = None;
    let resultado = (|| -> Result<(), String> {
        for (i, p) in plan.pasos.iter().enumerate() {
            let n = p.destino.file_name().unwrap();
            if tipo_real(&temporal.join(n))!=tipo_real(&p.origen)||p.reemplaza != existe(&p.destino) || (p.reemplaza && tipo_real(&p.destino)!=tipo_real(&p.origen)) {
                return Err(format!("El destino u origen cambió: {}", p.destino.display()));
            }
            if p.reemplaza {
                fs::rename(&p.destino, copia.join(n))
                    .map_err(|e| format!("No se pudo respaldar {}: {e}", p.destino.display()))?;
                movido_actual = Some(i);
            }
            fs::rename(temporal.join(n), &p.destino)
                .map_err(|e| format!("No se pudo activar {}: {e}", p.destino.display()))?;
            completados.push(i);
            movido_actual = None;
        }
        fs::rename(
            copia.join("manifiesto-pendiente.txt"),
            copia.join("manifiesto.txt"),
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let mut fallos = Vec::new();
        if let Some(i) = movido_actual {
            let p = &plan.pasos[i];
            if let Err(x) = fs::rename(copia.join(p.destino.file_name().unwrap()), &p.destino) {
                fallos.push(x.to_string());
            }
        }
        for i in completados.into_iter().rev() {
            let p = &plan.pasos[i];
            let n = p.destino.file_name().unwrap();
            if let Err(x) = fs::rename(&p.destino, temporal.join(n)) {
                fallos.push(x.to_string());
                continue;
            }
            if p.reemplaza {
                if let Err(x) = fs::rename(copia.join(n), &p.destino) {
                    fallos.push(x.to_string());
                }
            }
        }
        if fallos.is_empty() {
            let _ = fs::remove_dir_all(&temporal);
            return Err(format!("{e}. Se revirtieron los cambios."));
        }
        return Err(format!(
            "{e}. Reversión incompleta: {}. Conserva {} y {}",
            fallos.join("; "),
            copia.display(),
            temporal.display()
        ));
    }
    let _ = fs::remove_dir_all(&temporal);
    Ok(copia.to_path_buf())
}

/// Valida todo el manifiesto antes de retirar una carpeta. Conserva lo retirado dentro de la
/// copia, en vez de borrarlo. Una copia restaurada no se puede consumir dos veces.
pub fn deshacer(copia: &Path, config: &Path) -> Result<(), String> {
    let texto = fs::read_to_string(copia.join("manifiesto.txt"))
        .map_err(|e| format!("No hay manifiesto completo: {e}"))?;
    let mut filas = Vec::new();
    let mut nombres = std::collections::HashSet::new();
    for linea in texto.lines() {
        let (tipo, nombre) = linea.split_once(' ').ok_or("manifiesto mal formado")?;
        let archivo=matches!(tipo,"reemplazado-archivo"|"nuevo-archivo");
        let reemplazado=matches!(tipo,"reemplazado"|"reemplazado-archivo");
        if !matches!(tipo, "reemplazado" | "nuevo" | "reemplazado-archivo" | "nuevo-archivo")
            || (archivo&&!plataforma::archivo_config(nombre))
            || !nombre_seguro(nombre)
            || !nombres.insert(nombre)
        {
            return Err("manifiesto no válido".into());
        }
        let destino = config.join(nombre);
        if (existe(&destino) && tipo_real(&destino)!=Some(!archivo))
            || (reemplazado && tipo_real(&copia.join(nombre))!=Some(!archivo))
        {
            return Err(format!("Copia o destino no válido: {nombre}"));
        }
        filas.push((tipo, nombre));
    }
    if filas.is_empty() {
        return Err("Manifiesto vacío".into());
    }
    let retirados = copia.join(".gea-retirados");
    fs::create_dir(&retirados).map_err(|e| format!("No se puede reservar restauración: {e}"))?;
    let mut cambios: Vec<(&str, &str, bool, bool)> = Vec::new();
    let resultado = (|| -> Result<(), String> {
        for (tipo, nombre) in filas {
            let destino = config.join(nombre);
            let activo = existe(&destino);
            if activo {
                fs::rename(&destino, retirados.join(nombre)).map_err(|e| e.to_string())?;
            }
            cambios.push((tipo, nombre, activo, false));
            if matches!(tipo,"reemplazado"|"reemplazado-archivo") {
                fs::rename(copia.join(nombre), &destino).map_err(|e| e.to_string())?;
                cambios.last_mut().unwrap().3 = true;
            }
        }
        fs::rename(
            copia.join("manifiesto.txt"),
            copia.join("manifiesto-restaurado.txt"),
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let mut fallos = Vec::new();
        for (_, n, activo, restaurado) in cambios.into_iter().rev() {
            let d = config.join(n);
            if restaurado {
                if let Err(x) = fs::rename(&d, copia.join(n)) {
                    fallos.push(x.to_string());
                    continue;
                }
            }
            if activo {
                if let Err(x) = fs::rename(retirados.join(n), &d) {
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
    #[test]fn archivos_sueltos_plasma_wayfire_copia_y_restauracion(){
        let b=tmp("archivos-rc"); let repo=b.join("repo");let cfg=b.join("cfg");let copia=b.join("copia");
        fs::create_dir_all(repo.join(".config")).unwrap();fs::create_dir_all(&cfg).unwrap();
        fs::write(repo.join(".config/kwinrc"),"nuevo").unwrap();fs::write(repo.join(".config/wayfire.ini"),"nuevo wayfire").unwrap();fs::write(cfg.join("kwinrc"),"viejo").unwrap();
        let p=planificar(&repo,&cfg).unwrap();assert_eq!(p.pasos.len(),2);
        aplicar(&p,&copia).unwrap();assert_eq!(fs::read_to_string(cfg.join("kwinrc")).unwrap(),"nuevo");
        deshacer(&copia,&cfg).unwrap();assert_eq!(fs::read_to_string(cfg.join("kwinrc")).unwrap(),"viejo");assert!(!cfg.join("wayfire.ini").exists());
        fs::remove_dir_all(b).unwrap();
    }

}
