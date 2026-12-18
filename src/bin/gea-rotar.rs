//! gea-rotar [--aplicar] [--ignorar-juego]
//! Por defecto SIMULA. `--aplicar` ejecuta cambiar-perfil.sh (copia de seguridad incluida; el
//! cambio se nota al volver a iniciar sesión). `--ignorar-juego` solo se admite simulando.
use gea::biblioteca::{cargar, guardar, ruta_datos};
use gea::pausa::{debe_pausar, leer_clientes};
use gea::rotar::{decidir, Decision};
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let aplicar = args.iter().any(|a| a == "--aplicar");
    let ignorar_juego = args.iter().any(|a| a == "--ignorar-juego");
    if aplicar && ignorar_juego {
        eprintln!("--ignorar-juego no se admite con --aplicar: nunca se rota con un juego abierto");
        std::process::exit(2);
    }
    let ruta = ruta_datos();
    let mut lib = cargar(&ruta).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    let hay_juego = if ignorar_juego {
        false
    } else {
        match leer_clientes() {
            Ok(c) => debe_pausar(&c, &[]),
            // Si no se puede saber, se asume que hay juego: es lo seguro.
            Err(e) => {
                eprintln!("no se pudo leer las ventanas ({e}); se pospone por seguridad");
                true
            }
        }
    };
    match decidir(&lib, hay_juego) {
        Decision::Pospuesto => println!("POSPUESTO: hay un juego o pantalla completa; no se cambia nada"),
        Decision::SinCandidatos => println!("SIN CANDIDATOS: ningún escritorio verificado con perfil; no se cambia nada"),
        Decision::Cambiar(e) => {
            let perfil = e.perfil.clone().expect("candidato con perfil");
            let script = std::env::var("HOME").map(|h| format!("{h}/dotfiles-perfiles/cambiar-perfil.sh")).unwrap_or_default();
            let mut orden = Command::new("bash");
            orden.arg(&script);
            if !aplicar {
                orden.arg("--simular");
            }
            orden.arg(&perfil);
            println!("{} {} -> perfil «{}»", if aplicar { "APLICANDO" } else { "SIMULANDO" }, e.nombre, perfil);
            match orden.status() {
                Ok(s) if s.success() && aplicar => {
                    lib.ultimo = Some(e.id);
                    guardar(&ruta, &lib).expect("guardar biblioteca");
                    println!("Hecho. Se nota al volver a iniciar sesión.");
                }
                Ok(s) if s.success() => println!("Simulación correcta; no se guardó nada."),
                Ok(s) => {
                    eprintln!("cambiar-perfil.sh terminó con error ({s}); la rotación no avanza");
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("no se pudo ejecutar cambiar-perfil.sh: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
