//! Barrida manual del catálogo, misma persistencia que la ventana de Gea.
use gea::{descubrir, explorador};
fn main() {
    let categoria = std::env::args().nth(1);
    let ruta = explorador::ruta();
    let mut e = match explorador::cargar(&ruta) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    };
    let r = e.barrer(categoria.as_deref(), descubrir::buscar_con_curl);
    if let Err(e) = explorador::guardar(&ruta, &e) {
        eprintln!("{e}");
        std::process::exit(1)
    }
    println!(
        "{} nuevos · {} búsquedas · {} proyectos en catálogo",
        r.nuevos,
        r.consultadas,
        e.fichas.len()
    );
    if let Some(a) = r.aviso {
        println!("{a}");
    }
}
