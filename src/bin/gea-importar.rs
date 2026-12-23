//! gea-importar <url-repositorio>: añade a la biblioteca, descarga y analiza. No activa nada.
use gea::biblioteca::{cargar, guardar, ruta_datos};
use gea::importar::{analizar, clonar};
use gea::plataforma::{detectar_plataformas, sesion_instalada};

fn main() {
    let Some(url) = std::env::args().nth(1) else {
        eprintln!("uso: gea-importar <URL pública de GitHub, GitLab o Codeberg>");
        std::process::exit(2);
    };
    let ruta = ruta_datos();
    let mut lib = cargar(&ruta).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    let (id, nombre) = match lib.anadir_url(&url) {
        Ok(e) => (e.id.clone(), e.nombre.clone()),
        Err(m) => {
            eprintln!("no se añade: {m}");
            std::process::exit(1)
        }
    };
    let destino = ruta
        .parent()
        .expect("carpeta de datos")
        .join("repos")
        .join(&id);
    if let Err(m) = clonar(&url, &destino) {
        eprintln!("no se pudo descargar: {m}");
        std::process::exit(1);
    }
    let inf = analizar(&destino, false);
    guardar(&ruta, &lib).expect("guardar biblioteca");
    println!("Escritorio: {nombre} ({id}) — NO VERIFICADO, no se activa");
    println!("Config de Hyprland: {:?}", inf.ruta_hypr);
    println!("Formato: {}", inf.formato);
    println!(
        "Traducido con seguridad: {} | Sin verificar: {}",
        inf.traducidas, inf.sin_verificar
    );
    for d in detectar_plataformas(&destino) {
        println!(
            "Plataforma: {} en {} — sesión {} en este sistema",
            d.nombre,
            d.carpeta.display(),
            if sesion_instalada(d.nombre) {
                "INSTALADA"
            } else {
                "NO instalada (habría que instalarla aparte)"
            }
        );
    }
    println!(
        "Licencia en el repositorio: {}",
        if inf.tiene_licencia {
            "sí"
        } else {
            "NO (no redistribuir)"
        }
    );
}
