//! Búsqueda por tema de color: «dotfiles del mismo color». Se basa en el nombre del esquema
//! (catppuccin, gruvbox, nord…), que es lo que los autores ponen en el nombre, la descripción
//! o los temas del repositorio. No analiza imágenes: si no hay etiqueta, no se inventa.

use crate::descubrir::Candidato;

/// (nombre mostrado, palabras que lo identifican en minúsculas)
pub const TEMAS: &[(&str, &[&str])] = &[
    ("Catppuccin", &["catppuccin"]),
    ("Gruvbox", &["gruvbox"]),
    ("Nord", &["nord"]),
    ("Tokyo Night", &["tokyonight", "tokyo-night", "tokyo night"]),
    (
        "Rosé Pine",
        &["rose-pine", "rosepine", "rosé pine", "rose pine"],
    ),
    ("Dracula", &["dracula"]),
    ("Everforest", &["everforest"]),
    ("Kanagawa", &["kanagawa"]),
    ("One Dark", &["onedark", "one-dark", "one dark"]),
    ("Solarized", &["solarized"]),
];

/// Texto de búsqueda para GitHub: «hyprland dotfiles <tema>». None si el tema no se conoce.
pub fn consulta_para_tema(tema: &str) -> Option<String> {
    let t = tema.to_lowercase();
    TEMAS
        .iter()
        .find(|(nombre, claves)| nombre.to_lowercase() == t || claves.contains(&t.as_str()))
        .map(|(_, claves)| format!("hyprland dotfiles {}", claves[0].replace(' ', "-")))
}

/// Tema que declara un candidato en su nombre o descripción. Primera coincidencia.
pub fn etiquetar(c: &Candidato) -> Option<&'static str> {
    let texto = format!("{} {}", c.nombre_completo, c.descripcion).to_lowercase();
    TEMAS
        .iter()
        .find(|(_, claves)| claves.iter().any(|k| texto.contains(k)))
        .map(|(nombre, _)| *nombre)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cand(nombre: &str, desc: &str) -> Candidato {
        Candidato {
            id: nombre.into(),
            nombre_completo: nombre.into(),
            url: String::new(),
            descripcion: desc.into(),
            estrellas: 0,
            licencia: None,
            preview_url: None,
        }
    }

    #[test]
    fn consulta_por_tema_conocido_y_desconocido() {
        assert_eq!(
            consulta_para_tema("Catppuccin").unwrap(),
            "hyprland dotfiles catppuccin"
        );
        assert_eq!(
            consulta_para_tema("tokyo night").unwrap(),
            "hyprland dotfiles tokyonight"
        );
        assert!(consulta_para_tema("colorinche").is_none());
    }

    #[test]
    fn etiqueta_solo_si_el_autor_lo_declara() {
        assert_eq!(
            etiquetar(&cand("a/dots", "Gruvbox rice for Hyprland")),
            Some("Gruvbox")
        );
        assert_eq!(
            etiquetar(&cand("a/mocha-walls", "catppuccin wallpapers")),
            Some("Catppuccin")
        );
        assert_eq!(etiquetar(&cand("a/dots", "my config")), None);
    }
}
