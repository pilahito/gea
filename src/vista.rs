//! Ajustes de cómo se ve Gea: estilo de la interfaz y efecto al pasar de página.
//!
//! Aquí solo hay los ajustes y sus reglas. El dibujo del efecto «hoja» (pasar página de
//! libro) aún NO existe: hay que programarlo y verlo en pantalla.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Estilo {
    /// Ventana normal con barra lateral.
    Ventana,
    /// Páginas como un libro: cada escritorio es una página.
    Libro,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transicion {
    Ninguna,
    Desliza,
    /// Efecto de hoja de cuaderno. Solo tiene sentido en el estilo Libro.
    Hoja,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vista {
    pub estilo: Estilo,
    pub transicion: Transicion,
    /// false = sin animaciones (equipos justos, o por comodidad).
    pub animaciones: bool,
}

impl Default for Vista {
    fn default() -> Self {
        Vista {
            estilo: Estilo::Ventana,
            transicion: Transicion::Desliza,
            animaciones: true,
        }
    }
}

impl Vista {
    /// Efecto que realmente se debe usar tras aplicar las reglas.
    pub fn transicion_efectiva(&self) -> Transicion {
        if !self.animaciones {
            return Transicion::Ninguna;
        }
        match (self.estilo, self.transicion) {
            (Estilo::Ventana, Transicion::Hoja) => Transicion::Desliza,
            (_, t) => t,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn por_defecto_es_ventana_con_deslizamiento() {
        let v = Vista::default();
        assert_eq!(v.estilo, Estilo::Ventana);
        assert_eq!(v.transicion_efectiva(), Transicion::Desliza);
    }

    #[test]
    fn la_hoja_solo_vale_en_libro() {
        let mut v = Vista {
            estilo: Estilo::Ventana,
            transicion: Transicion::Hoja,
            animaciones: true,
        };
        assert_eq!(v.transicion_efectiva(), Transicion::Desliza);
        v.estilo = Estilo::Libro;
        assert_eq!(v.transicion_efectiva(), Transicion::Hoja);
    }

    #[test]
    fn sin_animaciones_no_hay_efecto_y_se_guarda_en_json() {
        let v = Vista {
            estilo: Estilo::Libro,
            transicion: Transicion::Hoja,
            animaciones: false,
        };
        assert_eq!(v.transicion_efectiva(), Transicion::Ninguna);
        let j = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<Vista>(&j).unwrap(), v);
    }
}
