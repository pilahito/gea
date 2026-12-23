//! Diagnóstico de una carpeta o de la sesión, pegable en scripts, sin IA.
use gea::{componentes, idioma::Idioma};
fn ejecutar() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut l = Idioma::desde(&gea::idioma::cargar_ajustes().idioma).unwrap_or_default();
    let mut ruta = None;
    let mut sesion = false;
    let mut json = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--lang" => {
                l = Idioma::desde(&args.next().ok_or("--lang es|en|pt|fr")?)
                    .ok_or("--lang es|en|pt|fr")?
            }
            "--json" => json = true,
            "--session" => sesion = true,
            "--help" | "-h" => {
                println!("gea-componentes <path> [--lang es|en|pt|fr] [--json]\ngea-componentes --session [--lang es|en|pt|fr] [--json]");
                return Ok(());
            }
            _ if !a.starts_with('-') && ruta.is_none() => ruta = Some(a),
            _ => return Err("Argumento no reconocido / Unknown argument".into()),
        }
    }
    let r = match (sesion, ruta) {
        (true, None) => componentes::sesion(),
        (false, Some(p)) => componentes::analizar(std::path::Path::new(&p))?,
        _ => return Err("gea-componentes <path> | --session".into()),
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
    } else {
        println!("{}", r.texto(l))
    }
    Ok(())
}
fn main() {
    if let Err(e) = ejecutar() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
