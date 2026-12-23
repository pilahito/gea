//! Barrida manual del catálogo, misma persistencia que la ventana de Gea.
use gea::{explorador, proveedores::FUENTES};
fn ejecutar() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--importar-catalogo") {
        let p = args.get(1).ok_or("Indica un archivo JSON de catálogo")?;
        let n = explorador::importar_archivo(std::path::Path::new(p))?;
        println!("{n} publicaciones incorporadas");
        return Ok(());
    }
    let fuente = args
        .iter()
        .position(|a| a == "--fuente")
        .map(|i| {
            let id = args.get(i + 1).ok_or("Falta la fuente")?;
            FUENTES
                .iter()
                .copied()
                .find(|f| f.id() == id)
                .ok_or("Fuente desconocida")
        })
        .transpose()?;
    let categoria = args.first().filter(|a| !a.starts_with("--"));
    let r = if let Some(i) = args.iter().position(|a| a == "--buscar") {
        explorador::buscar_texto(
            args.get(i + 1).ok_or("Indica texto de búsqueda")?,
            categoria.map(String::as_str),
            fuente,
        )?
    } else {
        explorador::actualizar(categoria.map(String::as_str), fuente)?
    };
    let total = explorador::cargar(&explorador::ruta())?.fichas.len();
    println!(
        "{} nuevos · {} búsquedas · {total} proyectos en catálogo",
        r.nuevos, r.consultadas
    );
    if let Some(a) = r.aviso {
        println!("{a}");
    }
    Ok(())
}
fn main() {
    if let Err(e) = ejecutar() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
