//! Decisión de rotación: pura y probable. La orden real (copia + cambio de perfil) la hace el binario.

use crate::biblioteca::{Biblioteca, Entrada};

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Hay un juego o pantalla completa: se salta esta vez y se deja para la siguiente.
    Pospuesto,
    /// No hay ningún escritorio verificado con perfil: no se cambia nada.
    SinCandidatos,
    Cambiar(Entrada),
}

pub fn decidir(lib: &Biblioteca, hay_juego: bool) -> Decision {
    if hay_juego {
        return Decision::Pospuesto;
    }
    match lib.siguiente() {
        Some(e) => Decision::Cambiar(e.clone()),
        None => Decision::SinCandidatos,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lib() -> Biblioteca {
        Biblioteca {
            entradas: vec![
                Entrada {
                    id: "a".into(),
                    nombre: "a".into(),
                    url: String::new(),
                    perfil: Some("pa".into()),
                    verificado: true,
                    favorito: false,
                },
                Entrada {
                    id: "b".into(),
                    nombre: "b".into(),
                    url: String::new(),
                    perfil: Some("pb".into()),
                    verificado: true,
                    favorito: false,
                },
            ],
            ultimo: None,
        }
    }

    #[test]
    fn con_juego_se_pospone_aunque_haya_candidatos() {
        assert_eq!(decidir(&lib(), true), Decision::Pospuesto);
    }

    #[test]
    fn sin_juego_elige_el_siguiente_en_orden() {
        let mut l = lib();
        assert!(matches!(decidir(&l, false), Decision::Cambiar(e) if e.id == "a"));
        l.ultimo = Some("a".into());
        assert!(matches!(decidir(&l, false), Decision::Cambiar(e) if e.id == "b"));
    }

    #[test]
    fn sin_verificados_no_cambia_nada() {
        assert_eq!(
            decidir(&Biblioteca::default(), false),
            Decision::SinCandidatos
        );
    }
}
