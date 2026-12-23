use gea::juego::hay_juego;

fn main() {
    println!(
        "{}",
        if hay_juego() {
            "PAUSAR fondo animado"
        } else {
            "fondo animado activo"
        }
    );
}
