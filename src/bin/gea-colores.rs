//! gea-colores <carpeta> [color]: cuenta los fondos por color dominante y, si das un color,
//! lista los que coinciden. Solo lee imágenes; no modifica nada.
use gea::color::{de_imagen, Color};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn imagenes(dir: &Path, salida: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != ".git") {
                imagenes(&p, salida);
            }
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| matches!(x.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
        {
            salida.push(p);
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("uso: gea-colores <carpeta> [color]");
        std::process::exit(2);
    };
    let filtro = args.next().map(|c| {
        Color::desde_nombre(&c).unwrap_or_else(|| {
            eprintln!("color desconocido: {c}");
            std::process::exit(2)
        })
    });
    let mut lista = Vec::new();
    imagenes(Path::new(&dir), &mut lista);
    lista.sort();
    let mut cuenta: HashMap<Color, usize> = HashMap::new();
    let mut fallos = 0;
    for p in &lista {
        match de_imagen(p) {
            Ok(c) => {
                *cuenta.entry(c).or_default() += 1;
                if Some(c) == filtro {
                    println!("{}", p.display());
                }
            }
            Err(_) => fallos += 1,
        }
    }
    eprintln!("{} imágenes, {} sin poder leer", lista.len(), fallos);
    let mut v: Vec<_> = cuenta.into_iter().collect();
    v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (c, n) in v {
        eprintln!("  {c:?}: {n}");
    }
}
