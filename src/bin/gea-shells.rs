//! gea-shells            lista los shells completos que funcionan en tu compositor
//! gea-shells --todos    lista todos, también los que no funcionan en tu compositor
//! gea-shells <id>       muestra cómo instalarlo, probarlo y quitarlo
//!
//! Solo informa: no instala nada ni ejecuta sudo. Los comandos los ejecutas tú.

use gea::catalogo;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let actual = catalogo::compositor_actual();
    let todos = args.iter().any(|a| a == "--todos");
    let shells = catalogo::cargar();

    if let Some(id) = args.iter().find(|a| !a.starts_with("--")) {
        let Some(s) = catalogo::buscar(&shells, id) else {
            eprintln!("No conozco el shell «{id}». Usa gea-shells --todos para ver la lista.");
            std::process::exit(1);
        };
        println!("{} — https://github.com/{}", s.nombre, s.repo);
        println!(
            "Motor: {} ({})",
            s.motor,
            if catalogo::motor_listo(&s) {
                "instalado"
            } else {
                "no instalado"
            }
        );
        println!("Compositores: {}", s.compositores.join(", "));
        if !catalogo::compatible(&s, actual) {
            println!(
                "AVISO: no funciona en tu compositor ({}).",
                actual.unwrap_or("?")
            );
        }
        println!("Instalar: {}", s.instalar);
        if let Some(p) = &s.probar {
            println!("Probar sin cambiar nada: {p}");
        }
        match &s.quitar {
            Some(q) => println!("Quitar: {q}"),
            None => {
                println!("Quitar: el proyecto no indica cómo; guarda antes una copia de ~/.config.")
            }
        }
        if !s.notas.is_empty() {
            println!("Novedades: {}", s.notas);
        }
        if s.pide_contrasena {
            println!("Pide contraseña: sí (instala paquetes). Gea no la pide ni la guarda.");
        }
        return;
    }

    println!(
        "Tu compositor: {}",
        actual.unwrap_or("no detectado (se muestran todos)")
    );
    let mut ocultos = 0;
    for s in &shells {
        if !todos && !catalogo::compatible(s, actual) {
            ocultos += 1;
            continue;
        }
        let motor = if catalogo::motor_listo(s) {
            "motor listo"
        } else {
            "falta el motor"
        };
        println!("  {:<12} {:<28} {:<11} {motor}", s.id, s.nombre, s.motor);
    }
    if ocultos > 0 {
        println!("({ocultos} no funcionan en tu compositor; usa --todos para verlos)");
    }
    println!("Detalles: gea-shells <id>");
}
