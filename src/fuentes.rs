//! Fuentes de fondos de la tienda de Gea y lo que de verdad se puede hacer con cada una.
//! Solo se marca como automático lo que está verificado; el resto es «solo enlace» (lo pegas tú).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acceso {
    /// Repositorio de GitHub: se puede descargar y analizar con `gea-importar`.
    GitHub,
    /// API pública documentada que permite buscar sin clave (verificado).
    ApiSinClave,
    /// Sin acceso automático verificado: el usuario pega el enlace de lo que quiere.
    SoloEnlace,
}

#[derive(Debug, Clone)]
pub struct Fuente {
    pub nombre: &'static str,
    pub url: &'static str,
    pub acceso: Acceso,
    pub nota: &'static str,
}

pub fn catalogo() -> Vec<Fuente> {
    use Acceso::*;
    vec![
        Fuente { nombre: "Walls Catppuccin Mocha", url: "https://github.com/orangci/walls-catppuccin-mocha", acceso: GitHub,
            nota: "~776 MB y sin licencia: uso personal, no redistribuir" },
        Fuente { nombre: "Wallhaven", url: "https://wallhaven.cc/", acceso: ApiSinClave,
            nota: "API v1 pública: búsqueda sin clave de fondos SFW, 45 llamadas/min; las imágenes siguen siendo de sus autores" },
        Fuente { nombre: "Unsplash", url: "https://unsplash.com/", acceso: SoloEnlace,
            nota: "Licencia libre (uso y redistribución), pero no permite recopilar sus fotos para un servicio equivalente; API sin verificar" },
        Fuente { nombre: "r/unixporn", url: "https://www.reddit.com/r/unixporn/", acceso: SoloEnlace,
            nota: "No se rastrea automáticamente: pegas el enlace del repositorio que veas allí" },
        Fuente { nombre: "r/wallpaper", url: "https://www.reddit.com/r/wallpaper/", acceso: SoloEnlace, nota: "Sin verificar; enlace manual" },
        Fuente { nombre: "r/wallpapers", url: "https://www.reddit.com/r/wallpapers/", acceso: SoloEnlace, nota: "Sin verificar; enlace manual" },
        Fuente { nombre: "Freepik", url: "https://www.freepik.com/", acceso: SoloEnlace, nota: "Sin verificar; licencias por recurso, enlace manual" },
        Fuente { nombre: "Wallpaperflare", url: "https://www.wallpaperflare.com/", acceso: SoloEnlace, nota: "Sin verificar; licencia por imagen incierta" },
        Fuente { nombre: "AlphaCoders", url: "https://wall.alphacoders.com/", acceso: SoloEnlace, nota: "Sin verificar; licencia por imagen incierta" },
    ]
}

/// Qué acceso tiene una URL pegada. Solo lo verificado cuenta como automático.
pub fn clasificar(url: &str) -> Acceso {
    let u = url.trim();
    if u.starts_with("https://github.com/") {
        Acceso::GitHub
    } else if u.starts_with("https://wallhaven.cc/") {
        Acceso::ApiSinClave
    } else {
        Acceso::SoloEnlace
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_lo_verificado_es_automatico() {
        assert_eq!(
            clasificar("https://github.com/orangci/walls-catppuccin-mocha"),
            Acceso::GitHub
        );
        assert_eq!(
            clasificar("https://wallhaven.cc/search?q=nord"),
            Acceso::ApiSinClave
        );
        assert_eq!(clasificar("https://www.freepik.com/x"), Acceso::SoloEnlace);
        assert_eq!(
            clasificar("https://www.reddit.com/r/unixporn/"),
            Acceso::SoloEnlace
        );
    }

    #[test]
    fn el_catalogo_contiene_las_nueve_fuentes_y_ninguna_automatica_sin_verificar() {
        let c = catalogo();
        assert_eq!(c.len(), 9);
        assert!(c.iter().filter(|f| f.acceso != Acceso::SoloEnlace).count() == 2);
    }
}
