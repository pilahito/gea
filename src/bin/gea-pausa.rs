use gea::pausa::{debe_pausar, leer_clientes};

fn main() {
    match leer_clientes() {
        Ok(c) => println!("{}", if debe_pausar(&c, &[]) { "PAUSAR fondo animado" } else { "fondo animado activo" }),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
