//! Etiquetas de contenido de un fondo («Pikachu», «Batman», «Anime», «Ciudad»…).
//!
//! Dos niveles, y el motor de IA es opcional y viene apagado:
//!  1. `SoloNombre` (sin IA, coste cero): lee el nombre del archivo y de sus carpetas.
//!  2. Un `Reconocedor` con modelo (p. ej. un CLIP pequeño): se enchufa por el mismo trait.
//!     Aún no hay ninguno integrado: ver la nota en el informe del proyecto.

use crate::color::{self, Color};
use std::path::Path;

/// (etiqueta mostrada, palabras que la identifican en minúsculas)
pub const CANDIDATAS: &[(&str, &[&str])] = &[
    ("Pikachu", &["pikachu"]),
    ("Pokémon", &["pokemon", "pokémon"]),
    ("Batman", &["batman"]),
    ("Anime", &["anime", "manga"]),
    (
        "Ciudad",
        &["city", "ciudad", "urban", "skyline", "cyberpunk"],
    ),
    ("Noche", &["night", "noche", "nocturn"]),
    (
        "Naturaleza",
        &[
            "forest", "bosque", "mountain", "montaña", "sea", "mar", "lake", "lago",
        ],
    ),
];

pub trait Reconocedor {
    fn nombre(&self) -> &str;
    /// Devuelve (etiqueta, confianza 0..1) para las candidatas que reconozca.
    fn etiquetar(&self, ruta: &Path, candidatas: &[&str]) -> Result<Vec<(String, f32)>, String>;
}

/// Nivel 1: sin IA. Solo mira el nombre del archivo y de sus carpetas.
pub struct SoloNombre;

impl Reconocedor for SoloNombre {
    fn nombre(&self) -> &str {
        "solo nombre de archivo (sin IA)"
    }

    fn etiquetar(&self, ruta: &Path, candidatas: &[&str]) -> Result<Vec<(String, f32)>, String> {
        let texto = ruta.to_string_lossy().to_lowercase();
        Ok(CANDIDATAS
            .iter()
            .filter(|(etq, _)| candidatas.contains(etq))
            .filter(|(_, claves)| claves.iter().any(|k| texto.contains(k)))
            .map(|(etq, _)| (etq.to_string(), 1.0))
            .collect())
    }
}

#[derive(Debug)]
pub struct FondoEtiquetado {
    pub color: Option<Color>,
    pub etiquetas: Vec<(String, f32)>,
}

pub fn etiquetar_fondo(ruta: &Path, motor: &dyn Reconocedor) -> FondoEtiquetado {
    let nombres: Vec<&str> = CANDIDATAS.iter().map(|(n, _)| *n).collect();
    FondoEtiquetado {
        color: color::de_imagen(ruta).ok(),
        etiquetas: motor.etiquetar(ruta, &nombres).unwrap_or_default(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_da_la_etiqueta_y_sin_pista_no_hay_etiqueta() {
        let todas: Vec<&str> = CANDIDATAS.iter().map(|(n, _)| *n).collect();
        let r = SoloNombre
            .etiquetar(Path::new("/fondos/Pikachu-yellow-wall.png"), &todas)
            .unwrap();
        assert!(r.iter().any(|(e, _)| e == "Pikachu"));
        let vacio = SoloNombre
            .etiquetar(Path::new("/fondos/img_0042.png"), &todas)
            .unwrap();
        assert!(vacio.is_empty());
    }

    #[test]
    fn la_carpeta_tambien_cuenta() {
        let todas: Vec<&str> = CANDIDATAS.iter().map(|(n, _)| *n).collect();
        let r = SoloNombre
            .etiquetar(Path::new("/fondos/batman/001.jpg"), &todas)
            .unwrap();
        assert_eq!(r[0].0, "Batman");
    }

    #[test]
    fn solo_devuelve_las_candidatas_pedidas() {
        let r = SoloNombre
            .etiquetar(Path::new("/x/pikachu.png"), &["Batman"])
            .unwrap();
        assert!(r.is_empty());
    }
}
