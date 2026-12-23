//! gea-instalar <id-de-la-biblioteca> [--aplicar] [--hardware | --sin-hardware] [--auto-rollback]
//! gea-instalar <id> --deshacer <carpeta-de-copia>
//!
//! Por defecto SIMULA: muestra qué copiaría a ~/.config y qué guardaría en copia.

use gea::{biblioteca, hardware, instalar, juego, rollback};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(id) = args.first() else {
        eprintln!("uso: gea-instalar <id> [--aplicar] [--hardware | --sin-hardware] [--auto-rollback] | --deshacer <copia>");
        std::process::exit(2);
    };
    if !rollback::copia_id_seguro(id) {
        eprintln!("Identificador de repositorio no válido: {id}");
        std::process::exit(2);
    }
    let datos = biblioteca::ruta_datos();
    let base = datos.parent().expect("carpeta de datos").to_path_buf();
    let repo = base.join("repos").join(id);
    if !repo.is_dir() {
        eprintln!(
            "No está descargado: {}. Usa antes gea-importar.",
            repo.display()
        );
        std::process::exit(1);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).expect("HOME");
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or(home.join(".config"));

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
    println!(
        "Plataformas: {}",
        if nombres.is_empty() {
            "ninguna (sirve en cualquier compositor)".to_string()
        } else {
            nombres.join(", ")
        }
    );
    println!(
        "Motores de shell: {}",
        if motores.is_empty() {
            "ninguno".to_string()
        } else {
            motores.join(", ")
        }
    );
    println!(
        "Configuración del repositorio: {}",
        plan.raiz_config.display()
    );
    for p in &plan.pasos {
        let marca = if p.reemplaza {
            "REEMPLAZA (se guarda copia)"
        } else {
            "nuevo"
        };
        println!(
            "  {} -> {}  [{marca}]",
            p.origen.display(),
            p.destino.display()
        );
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

    if let Some(i) = args.iter().position(|a| a == "--deshacer") {
        let Some(copia) = args.get(i + 1) else {
            eprintln!("Falta la carpeta de copia");
            std::process::exit(2);
        };
        match instalar::deshacer(&PathBuf::from(copia), &config) {
            Ok(()) => println!("Deshecho."),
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
    let copia_id = format!("{id}-{sello}");
    let copia = base.join("copias").join(&copia_id);
    let usar_hardware =
        args.iter().any(|a| a == "--hardware") && !args.iter().any(|a| a == "--sin-hardware");
    let auto_rollback = args.iter().any(|a| a == "--auto-rollback");
    let dir_hw = hardware::dir_hardware();

    if usar_hardware {
        if let Err(e) = hardware::capturar_hardware(&config, &dir_hw, false) {
            eprintln!("Aviso: no se pudo capturar hardware previo: {e}");
        }
    }

    let resultado = if usar_hardware {
        instalar::aplicar_con_hardware(&plan, &copia, &dir_hw).map(|(c, iny)| {
            if let Some(i) = iny {
                println!(
                    "Hardware inyectado en {} ({} monitores ajenos comentados).",
                    i.archivo_destino.display(),
                    i.monitores_comentados
                );
            }
            c
        })
    } else {
        instalar::aplicar(&plan, &copia)
    };

    match resultado {
        Ok(c) => {
            println!(
                "Instalado. Copia en {}\nPara deshacer: gea-instalar {id} --deshacer {}",
                c.display(),
                c.display()
            );
            if auto_rollback {
                let plat = plan
                    .plataformas
                    .first()
                    .map(|p| p.nombre)
                    .unwrap_or("desconocida");
                match rollback::iniciar_transaccion(
                    &copia_id,
                    plat,
                    &config,
                    rollback::SEGUNDOS_POR_DEFECTO,
                ) {
                    Ok((pend, aviso)) => {
                        println!(
                            "Auto-rollback activo ({}s, vence en {}). Si algo falla ejecuta: gea panic",
                            rollback::SEGUNDOS_POR_DEFECTO,
                            pend.expira_unix
                        );
                        if let Some(a) = aviso {
                            eprintln!("Aviso al recargar compositor: {a}");
                        }
                    }
                    Err(e) => eprintln!("Aviso: no se pudo iniciar auto-rollback: {e}"),
                }
            }
        }
        Err(e) => eprintln!("Error: {e}. Lo ya movido está en {}", copia.display()),
    }
}
