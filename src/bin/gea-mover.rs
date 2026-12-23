//! Mueve explícitamente una ventana identificada por dirección a un monitor adyacente.
fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let r = match a.as_slice() {
        [dir, lado] if matches!(lado.as_str(), "izquierda" | "derecha") => {
            gea::ventanas::mover_monitor(dir, lado == "derecha")
        }
        _ => Err("gea-mover <dirección 0x...> izquierda|derecha".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1)
    } else {
        println!("ok")
    }
}
