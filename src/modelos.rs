//! Catálogo de modelos de reconocimiento de imágenes para el selector de «Configuración».
//!
//! Gea NO incluye ningún peso. Cada modelo se descarga solo tras mostrar la lista y pulsar
//! confirmar. Los datos salen de las fichas oficiales; lo que no se pudo verificar va marcado.

#[derive(Debug, Clone, PartialEq)]
pub struct Modelo {
    pub id: &'static str,
    pub nombre: &'static str,
    /// Qué hace y para quién conviene, en una frase.
    pub descripcion: &'static str,
    pub licencia: &'static str,
    /// false = la licencia no se leyó en su ficha: hay que mostrar el aviso.
    pub licencia_verificada: bool,
    /// Texto libre sobre el tamaño (los datos vienen de fichas distintas).
    pub tamano: &'static str,
    /// Acierto zero-shot en ImageNet (%), si la ficha lo da. No mide Pikachu ni Batman.
    pub acierto_imagenet: Option<f32>,
    pub ficha: &'static str,
    /// Condiciones extra que el botón debe enseñar antes de descargar.
    pub aviso: Option<&'static str>,
}

const AVISO_APPLE: &str = "Licencia de Apple: uso personal, no transferible y revocable. \
Gea no lo incluye: se descarga desde su fuente oficial.";

pub const CATALOGO: &[Modelo] = &[
    Modelo {
        id: "tinyclip-8m",
        nombre: "TinyCLIP 8M (Microsoft)",
        descripcion: "El más ligero y libre. Rápido en CPU, pero reconoce poco: sirve para ideas \
generales (ciudad, bosque), no se sabe si distingue Pikachu o Batman.",
        licencia: "MIT",
        licencia_verificada: true,
        tamano: "imagen 8M + texto 3M de parámetros (según su nombre)",
        acierto_imagenet: Some(41.1),
        ficha: "https://huggingface.co/wkcn/TinyCLIP-ViT-8M-16-Text-3M-YFCC15M",
        aviso: None,
    },
    Modelo {
        id: "tinyclip-39m",
        nombre: "TinyCLIP 39M/16 (Microsoft)",
        descripcion: "Punto medio: bastante más preciso que el de 8M y aún pequeño.",
        licencia: "MIT (sin comprobar en su ficha; la del de 8M sí lo dice)",
        licencia_verificada: false,
        tamano: "imagen 39M + texto 19M de parámetros (según su nombre)",
        acierto_imagenet: Some(63.5),
        ficha: "https://github.com/wkcn/TinyCLIP-model-zoo",
        aviso: Some("Licencia sin comprobar en su ficha: revísala antes de redistribuir."),
    },
    Modelo {
        id: "tinyclip-45m",
        nombre: "TinyCLIP 45M/32 (Microsoft)",
        descripcion: "Mitad de grande que CLIP B/32 con un acierto parecido: buen equilibrio.",
        licencia: "MIT (sin comprobar en su ficha; la del de 8M sí lo dice)",
        licencia_verificada: false,
        tamano: "imagen 45M + texto 18M de parámetros (según su nombre)",
        acierto_imagenet: Some(61.4),
        ficha: "https://github.com/wkcn/TinyCLIP-model-zoo",
        aviso: Some("Licencia sin comprobar en su ficha: revísala antes de redistribuir."),
    },
    Modelo {
        id: "laion-b32",
        nombre: "CLIP ViT-B/32 LAION-2B",
        descripcion: "Más preciso y con licencia libre, pero pesado para CPU. Para quien \
prefiere acierto antes que velocidad.",
        licencia: "MIT",
        licencia_verificada: true,
        tamano: "unos 151M de parámetros (dato de una web de terceros)",
        acierto_imagenet: Some(66.6),
        ficha: "https://huggingface.co/laion/CLIP-ViT-B-32-laion2B-s34B-b79K",
        aviso: None,
    },
    Modelo {
        id: "siglip-base",
        nombre: "SigLIP base (Google)",
        descripcion: "Variante moderna de CLIP. Es grande para este uso; solo si tu PC \
va sobrado y no hay juego abierto.",
        licencia: "Apache 2.0",
        licencia_verificada: true,
        tamano: "unos 203M de parámetros (dato de una web de terceros)",
        acierto_imagenet: None,
        ficha: "https://huggingface.co/google/siglip-base-patch16-224",
        aviso: None,
    },
    Modelo {
        id: "mobileclip-s0",
        nombre: "MobileCLIP S0 (Apple)",
        descripcion: "Pequeño y preciso para su tamaño; pensado para móviles. La licencia \
es la pega.",
        licencia: "Apple ASCL (limitada)",
        licencia_verificada: true,
        tamano: "imagen 11,4M + texto 42,4M de parámetros",
        acierto_imagenet: Some(67.8),
        ficha: "https://github.com/apple/ml-mobileclip",
        aviso: Some(AVISO_APPLE),
    },
    Modelo {
        id: "mobileclip2-s0",
        nombre: "MobileCLIP2 S0 (Apple)",
        descripcion: "Versión nueva del anterior, algo más precisa con el mismo tamaño.",
        licencia: "Apple AMLR (limitada)",
        licencia_verificada: true,
        tamano: "imagen 11,4M + texto 42,4M de parámetros",
        acierto_imagenet: Some(71.5),
        ficha: "https://huggingface.co/timm/MobileCLIP2-S0-OpenCLIP",
        aviso: Some(AVISO_APPLE),
    },
    Modelo {
        id: "openai-b32",
        nombre: "CLIP ViT-B/32 (OpenAI)",
        descripcion: "El CLIP original, la referencia con la que se comparan los demás.",
        licencia: "sin leer",
        licencia_verificada: false,
        tamano: "sin verificar",
        acierto_imagenet: None,
        ficha: "https://huggingface.co/openai/clip-vit-base-patch32",
        aviso: Some("Licencia sin leer. La ficha lo presenta como resultado de investigación."),
    },
];

pub fn por_id(id: &str) -> Option<&'static Modelo> {
    CATALOGO.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_unicos_y_todos_con_descripcion() {
        let ids: HashSet<_> = CATALOGO.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), CATALOGO.len());
        assert!(CATALOGO
            .iter()
            .all(|m| !m.descripcion.is_empty() && m.ficha.starts_with("https://")));
    }

    #[test]
    fn licencia_sin_verificar_siempre_lleva_aviso() {
        assert!(CATALOGO
            .iter()
            .filter(|m| !m.licencia_verificada)
            .all(|m| m.aviso.is_some()));
    }

    #[test]
    fn los_de_apple_enseñan_su_aviso() {
        for id in ["mobileclip-s0", "mobileclip2-s0"] {
            assert!(por_id(id).unwrap().aviso.unwrap().contains("Apple"));
        }
        assert!(por_id("no-existe").is_none());
    }
}
