//! Búsqueda «inteligente» por tipo: dotfiles, widgets y fondos.
//!
//! Solo construye la consulta y ordena los resultados; la petición a GitHub la sigue
//! haciendo `descubrir`. Los resultados son candidatos SIN verificar: nada se activa solo.

use crate::descubrir::Candidato;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tipo {
    Dotfiles,
    Widgets,
    Fondos,
}

/// Deja solo lo que `descubrir` admite en una consulta: `[A-Za-z0-9 _.-]`.
fn limpiar(texto: &str) -> String {
    texto
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `tema`: p. ej. "catppuccin". `color`: nombre en inglés, p. ej. "yellow".
/// `shell`: el del perfil activo, p. ej. "quickshell" o "noctalia".
pub fn consulta(
    tipo: Tipo,
    tema: Option<&str>,
    color: Option<&str>,
    shell: Option<&str>,
) -> String {
    let base = match tipo {
        Tipo::Dotfiles => "hyprland dotfiles".to_string(),
        Tipo::Widgets => format!("{} widgets", shell.unwrap_or("hyprland")),
        Tipo::Fondos => "wallpapers".to_string(),
    };
    let mut partes = vec![base];
    if let Some(t) = tema {
        partes.push(t.to_string());
    }
    if let Some(c) = color {
        partes.push(c.to_string());
    }
    limpiar(&partes.join(" "))
}

/// Puntúa un candidato: más estrellas (en escala logarítmica), licencia declarada y
/// coincidencia con el shell activo. Sirve para ordenar, no para fiarse.
pub fn puntuar(c: &Candidato, shell: Option<&str>) -> f64 {
    let mut p = ((c.estrellas as f64) + 1.0).ln();
    if c.licencia.is_some() {
        p += 1.0;
    }
    if let Some(s) = shell {
        let s = s.to_lowercase();
        let texto = format!("{} {}", c.nombre_completo, c.descripcion).to_lowercase();
        if texto.contains(&s) {
            p += 2.0;
        }
    }
    p
}

pub fn ordenar(mut v: Vec<Candidato>, shell: Option<&str>) -> Vec<Candidato> {
    v.sort_by(|a, b| {
        puntuar(b, shell)
            .partial_cmp(&puntuar(a, shell))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cand(nombre: &str, desc: &str, est: u64, lic: Option<&str>) -> Candidato {
        Candidato {
            id: nombre.into(),
            nombre_completo: nombre.into(),
            url: format!("https://github.com/{nombre}"),
            descripcion: desc.into(),
            estrellas: est,
            licencia: lic.map(String::from),
            preview_url: None,
        }
    }

    #[test]
    fn la_consulta_combina_tipo_tema_y_color_y_se_limpia() {
        assert_eq!(
            consulta(Tipo::Fondos, Some("catppuccin"), Some("yellow"), None),
            "wallpapers catppuccin yellow"
        );
        assert_eq!(
            consulta(Tipo::Widgets, None, None, Some("quickshell")),
            "quickshell widgets"
        );
        assert!(!consulta(Tipo::Dotfiles, Some("a&b;rm -rf"), None, None).contains(['&', ';']));
    }

    #[test]
    fn el_shell_activo_y_la_licencia_suben_en_la_lista() {
        let v = vec![
            cand("x/otro", "widgets", 500, None),
            cand(
                "y/noctalia-widgets",
                "plugins para noctalia",
                50,
                Some("MIT"),
            ),
        ];
        let o = ordenar(v, Some("noctalia"));
        assert_eq!(o[0].nombre_completo, "y/noctalia-widgets");
    }
}
