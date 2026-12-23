fn main() {
    let Some(url) = std::env::args().nth(1) else {
        eprintln!("Uso: gea-revisar-flatpak https://flathub.org/apps/ID");
        std::process::exit(2)
    };
    match gea::paquetes::revisar(&url) {
        Ok(p) => println!("{}\n{}\n{}", p.id, p.referencia, p.metadatos),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
