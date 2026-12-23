//! Idioma de Gea (Configuración): textos de la interfaz por catálogo (sin IA, coste cero)
//! y traducción opcional del contenido de terceros (descripciones de repositorios) con caché.
//!
//! Por defecto NO se envía ningún texto a internet: el motor por defecto es `Ninguno`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Motor {
    /// No traduce: se muestra el texto original.
    #[default]
    Ninguno,
    /// Motor local sin LLM (por verificar cuál se integra).
    Local,
    /// Servicio en línea: envía el texto fuera del PC. Solo si el usuario lo activa.
    EnLinea,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ajustes {
    pub idioma: String,
    pub motor: Motor,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            idioma: "es".into(),
            motor: Motor::Ninguno,
        }
    }
}

/// Catálogo de textos de la interfaz: clave -> texto. Si falta, cae al español y luego a la clave.
#[derive(Debug, Default)]
pub struct Catalogo {
    pub elegido: HashMap<String, String>,
    pub base_es: HashMap<String, String>,
}

impl Catalogo {
    pub fn t<'a>(&'a self, clave: &'a str) -> &'a str {
        self.elegido
            .get(clave)
            .or_else(|| self.base_es.get(clave))
            .map(String::as_str)
            .unwrap_or(clave)
    }
}

/// Hash FNV-1a de 64 bits: estable entre versiones, apto para claves de caché en disco.
pub fn fnv1a(texto: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in texto.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Cache {
    pub entradas: HashMap<String, String>,
}

/// Traduce `texto` según los ajustes. `motor_fn` hace la traducción real (inyectable y probable).
/// Devuelve el original si el motor es `Ninguno`, si el idioma coincide con el de origen
/// o si el motor falla: nunca inventa una traducción.
pub fn traducir<F>(a: &Ajustes, origen: &str, texto: &str, cache: &mut Cache, motor_fn: F) -> String
where
    F: FnOnce(&str, &str) -> Result<String, String>,
{
    if a.motor == Motor::Ninguno || a.idioma == origen || texto.trim().is_empty() {
        return texto.to_string();
    }
    let clave = format!("{:?}:{}:{:016x}", a.motor, a.idioma, fnv1a(texto));
    if let Some(hecho) = cache.entradas.get(&clave) {
        return hecho.clone();
    }
    match motor_fn(texto, &a.idioma) {
        Ok(t) => {
            cache.entradas.insert(clave, t.clone());
            t
        }
        Err(_) => texto.to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::Cell;

    fn ajustes(motor: Motor, idioma: &str) -> Ajustes {
        Ajustes {
            idioma: idioma.into(),
            motor,
        }
    }

    #[test]
    fn por_defecto_no_traduce_ni_envia_nada() {
        let llamadas = Cell::new(0);
        let mut c = Cache::default();
        let r = traducir(&Ajustes::default(), "en", "hello", &mut c, |_, _| {
            llamadas.set(llamadas.get() + 1);
            Ok("hola".into())
        });
        assert_eq!(r, "hello");
        assert_eq!(llamadas.get(), 0);
    }

    #[test]
    fn usa_cache_la_segunda_vez() {
        let llamadas = Cell::new(0);
        let mut c = Cache::default();
        let a = ajustes(Motor::Local, "es");
        for _ in 0..2 {
            let r = traducir(&a, "en", "hello", &mut c, |_, _| {
                llamadas.set(llamadas.get() + 1);
                Ok("hola".into())
            });
            assert_eq!(r, "hola");
        }
        assert_eq!(llamadas.get(), 1);
    }

    #[test]
    fn si_el_motor_falla_devuelve_el_original() {
        let mut c = Cache::default();
        let r = traducir(
            &ajustes(Motor::EnLinea, "es"),
            "en",
            "hello",
            &mut c,
            |_, _| Err("sin red".into()),
        );
        assert_eq!(r, "hello");
        assert!(c.entradas.is_empty());
    }

    #[test]
    fn catalogo_cae_a_espanol_y_luego_a_la_clave() {
        let mut cat = Catalogo::default();
        cat.base_es.insert("inicio".into(), "Inicio".into());
        cat.elegido.insert("tareas".into(), "Tasks".into());
        assert_eq!(cat.t("tareas"), "Tasks");
        assert_eq!(cat.t("inicio"), "Inicio");
        assert_eq!(cat.t("otra"), "otra");
    }
}

/// Idiomas incluidos localmente en el diagnóstico; sin servicios de traducción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Idioma {
    #[default]
    Es,
    En,
    Pt,
    Fr,
}
impl Idioma {
    pub const TODOS: [Self; 4] = [Self::Es, Self::En, Self::Pt, Self::Fr];
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Pt => "pt",
            Self::Fr => "fr",
        }
    }
    pub fn desde(c: &str) -> Option<Self> {
        match c {
            "es" => Some(Self::Es),
            "en" => Some(Self::En),
            "pt" => Some(Self::Pt),
            "fr" => Some(Self::Fr),
            _ => None,
        }
    }
    pub fn elegir<'a>(self, es: &'a str, en: &'a str, pt: &'a str, fr: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::En => en,
            Self::Pt => pt,
            Self::Fr => fr,
        }
    }
}
pub fn ruta_ajustes() -> std::path::PathBuf {
    crate::biblioteca::ruta_datos().with_file_name("idioma.json")
}
pub fn cargar_ajustes() -> Ajustes {
    std::fs::read(ruta_ajustes())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn guardar_idioma(i: Idioma) -> Result<(), String> {
    let mut a = cargar_ajustes();
    a.idioma = i.codigo().into();
    crate::biblioteca::guardar_json(&ruta_ajustes(), &a)
}
