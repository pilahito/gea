//! gea-instalar <id-de-la-biblioteca> [--aplicar]
//! gea-instalar <id> --deshacer <carpeta-de-copia>
//! Opciones: --sin-botones y --sin-dock desactivan esa pieza solo en esta ejecución.
//!
//! Por defecto SIMULA: muestra qué copiaría a ~/.config y qué guardaría en copia.

use gea::{biblioteca, decoracion, instalar, juego};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(id) = args.first() else {
        eprintln!("uso: gea-instalar <id> [--aplicar | --deshacer <copia>]");
        std::process::exit(2);
    };
    let datos = biblioteca::ruta_datos();
    let base = datos.parent().expect("carpeta de datos").to_path_buf();
    let repo = base.join("repos").join(id);
    if !repo.is_dir() {
        eprintln!("No está descargado: {}. Usa antes gea-importar.", repo.display());
        std::process::exit(1);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).expect("HOME");
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or(home.join(".config"));

    let mut plan = match instalar::planificar(&repo, &config) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("No se puede instalar: {e}");
            std::process::exit(1);
        }
    };
    if let Some(i) = args.iter().position(|a| a == "--carpetas") {
        if let Some(lista) = args.get(i + 1) {
            let elegidas: Vec<String> = lista.split(',').map(|x| x.trim().to_string()).collect();
            instalar::incluir(&mut plan, &elegidas, &config);
        }
    }
    let nombres: Vec<_> = plan.plataformas.iter().map(|p| p.nombre).collect();
    let motores: Vec<_> = plan.motores.iter().map(|m| m.nombre).collect();
    println!("Plataformas: {}", if nombres.is_empty() { "ninguna (sirve en cualquier compositor)".to_string() } else { nombres.join(", ") });
    println!("Motores de shell: {}", if motores.is_empty() { "ninguno".to_string() } else { motores.join(", ") });
    println!("Configuración del repositorio: {}", plan.raiz_config.display());
    for p in &plan.pasos {
        let marca = if p.reemplaza { "REEMPLAZA (se guarda copia)" } else { "nuevo" };
        println!("  {} -> {}  [{marca}]", p.origen.display(), p.destino.display());
    }
    for d in &plan.dudosas {
        println!("OMITIDA (sin .config, no verificada): {d}");
    }
    for s in &plan.de_sistema {
        println!("PANTALLA DE INICIO (requiere administrador, no se aplica): {s}");
    }
    for m in &plan.motores_faltan {
        println!("AVISO: el motor {m} no está instalado. Instálalo con tu gestor de paquetes (necesita contraseña).");
    }
    for s in &plan.sesiones_faltan {
        println!("AVISO: la sesión {s} no está instalada. Instálala aparte (necesita contraseña).");
    }

    let mut ajustes = decoracion::cargar_ajustes(&decoracion::ruta_ajustes());
    if args.iter().any(|a| a == "--sin-botones") {
        ajustes.botones = false;
    }
    if args.iter().any(|a| a == "--sin-dock") {
        ajustes.dock = false;
    }
    let deco = decoracion::planificar(&repo, &ajustes);
    println!("{}", deco.botones.texto("Botones − □ ✕"));
    println!("{}", deco.dock.texto("Dock"));
    let hyprland_lua = config.join("hypr").join("hyprland.lua");

    if let Some(i) = args.iter().position(|a| a == "--deshacer") {
        let Some(copia) = args.get(i + 1) else {
            eprintln!("Falta la carpeta de copia");
            std::process::exit(2);
        };
        match instalar::deshacer(&PathBuf::from(copia), &config) {
            Ok(()) => {
                if let Err(e) = decoracion::quitar(&base, &hyprland_lua) {
                    eprintln!("Aviso: no se pudo quitar la decoración: {e}");
                }
                println!("Deshecho.");
            }
            Err(e) => eprintln!("Error al deshacer: {e}"),
        }
        return;
    }
    if !args.iter().any(|a| a == "--aplicar") {
        println!("SIMULACIÓN: no se ha cambiado nada. Añade --aplicar para instalar.");
        return;
    }
    if juego::hay_juego() {
        println!("POSPUESTO: hay un juego abierto (o no se pudo comprobar).");
        return;
    }
    let sello = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let copia = base.join("copias").join(format!("{id}-{sello}"));
    match instalar::aplicar(&plan, &copia) {
        Ok(c) => {
            println!("Instalado. Copia en {}\nPara deshacer: gea-instalar {id} --deshacer {}", c.display(), c.display());
            match decoracion::aplicar(&deco, &base, &hyprland_lua) {
                Ok(avisos) => avisos.iter().for_each(|a| println!("AVISO: {a}")),
                Err(e) => eprintln!("Aviso: la decoración no se pudo aplicar: {e}"),
            }
        }
        Err(e) => eprintln!("Error: {e}. Lo ya movido está en {}", copia.display()),
    }
}
