//! Color dominante de una imagen, para buscar «fondos amarillos» entre los que ya tienes.
//! Se calcula sobre una miniatura: ponderando cada píxel por su saturación y brillo, para que
//! el gris, el blanco y el negro no ganen a los colores reales.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Rojo,
    Naranja,
    Amarillo,
    Verde,
    Cian,
    Azul,
    Morado,
    Rosa,
    /// Sin color dominante (grises, blanco y negro).
    Neutro,
}

impl Color {
    pub fn desde_nombre(n: &str) -> Option<Color> {
        Some(match n.trim().to_lowercase().as_str() {
            "rojo" | "red" => Color::Rojo,
            "naranja" | "orange" => Color::Naranja,
            "amarillo" | "yellow" => Color::Amarillo,
            "verde" | "green" => Color::Verde,
            "cian" | "cyan" => Color::Cian,
            "azul" | "blue" => Color::Azul,
            "morado" | "purple" => Color::Morado,
            "rosa" | "pink" => Color::Rosa,
            "neutro" | "gris" | "gray" | "grey" => Color::Neutro,
            _ => return None,
        })
    }
}

/// RGB -> (tono 0..360, saturación 0..1, brillo 0..1)
pub fn a_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn cubeta(h: f32) -> Color {
    match h {
        h if h < 15.0 || h >= 345.0 => Color::Rojo,
        h if h < 40.0 => Color::Naranja,
        h if h < 70.0 => Color::Amarillo,
        h if h < 165.0 => Color::Verde,
        h if h < 200.0 => Color::Cian,
        h if h < 255.0 => Color::Azul,
        h if h < 295.0 => Color::Morado,
        _ => Color::Rosa,
    }
}

pub fn dominante(pixeles: &[[u8; 3]]) -> Color {
    let mut peso = [0.0f32; 8];
    let mut total = 0.0f32;
    for p in pixeles {
        let (h, s, v) = a_hsv(p[0], p[1], p[2]);
        total += 1.0;
        if s < 0.2 || v < 0.15 {
            continue; // gris, blanco o negro: no cuenta como color
        }
        let w = s * v;
        let i = match cubeta(h) {
            Color::Rojo => 0,
            Color::Naranja => 1,
            Color::Amarillo => 2,
            Color::Verde => 3,
            Color::Cian => 4,
            Color::Azul => 5,
            Color::Morado => 6,
            _ => 7,
        };
        peso[i] += w;
    }
    let (mejor, valor) =
        peso.iter()
            .enumerate()
            .fold((0, 0.0f32), |a, (i, &w)| if w > a.1 { (i, w) } else { a });
    // Si el color ganador no llega al 5 % de los píxeles (ponderado), la imagen es neutra.
    if total == 0.0 || valor / total < 0.05 {
        return Color::Neutro;
    }
    [
        Color::Rojo,
        Color::Naranja,
        Color::Amarillo,
        Color::Verde,
        Color::Cian,
        Color::Azul,
        Color::Morado,
        Color::Rosa,
    ][mejor]
}

/// Abre una imagen (png, jpeg, webp), la reduce y devuelve su color dominante.
pub fn de_imagen(ruta: &Path) -> Result<Color, String> {
    let img = image::open(ruta).map_err(|e| e.to_string())?;
    let mini = img.thumbnail(64, 64).to_rgb8();
    let pix: Vec<[u8; 3]> = mini.pixels().map(|p| p.0).collect();
    Ok(dominante(&pix))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn amarillo_puro_y_pikachu_son_amarillos() {
        assert_eq!(dominante(&vec![[255, 255, 0]; 100]), Color::Amarillo);
        assert_eq!(dominante(&vec![[250, 205, 40]; 100]), Color::Amarillo);
    }

    #[test]
    fn otros_colores_y_neutros() {
        assert_eq!(dominante(&[[0, 0, 255]; 50]), Color::Azul);
        assert_eq!(dominante(&[[30, 200, 40]; 50]), Color::Verde);
        assert_eq!(dominante(&[[128, 128, 128]; 50]), Color::Neutro);
        assert_eq!(dominante(&[[0, 0, 0]; 50]), Color::Neutro);
    }

    #[test]
    fn mucho_gris_con_poco_amarillo_sigue_siendo_neutro() {
        let mut p = vec![[120, 120, 120]; 98];
        p.extend(vec![[255, 255, 0]; 2]);
        assert_eq!(dominante(&p), Color::Neutro);
    }

    #[test]
    fn nombres_en_espanol_e_ingles() {
        assert_eq!(Color::desde_nombre("Amarillo"), Some(Color::Amarillo));
        assert_eq!(Color::desde_nombre("yellow"), Some(Color::Amarillo));
        assert_eq!(Color::desde_nombre("pikachu"), None);
    }
}
