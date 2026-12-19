//! Biblioteca de escritorios de Gea: se llena pegando una URL de repositorio de GitHub
//! y rota en orden entre los escritorios VERIFICADOS. Nunca rota si hay un juego abierto.
//!
//! Seguridad: un escritorio nuevo entra como `verificado = false` y no participa en la
//! rotación hasta que el usuario lo marque. Así no se arranca nunca en uno sin probar.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entrada {
    pub id: String,
    pub nombre: String,
    pub url: String,
    /// Nombre del perfil en ~/dotfiles-perfiles (lo que entiende cambiar-perfil.sh).
    pub perfil: Option<String>,
    #[serde(default)]
    pub verificado: bool,
    #[serde(default)]
    pub favorito: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Biblioteca {
    pub entradas: Vec<Entrada>,
    /// id del último escritorio al que se rotó.
    pub ultimo: Option<String>,
}

/// Acepta SOLO enlaces de repositorio de GitHub. Devuelve (propietario, repositorio).
pub fn parsear_url_github(url: &str) -> Result<(String, String), String> {
    let r = crate::origen::repositorio(url)?;
    if r.host != "github.com" {
        return Err("No es GitHub".into());
    }
    let (a, b) = r.ruta.split_once('/').ok_or("Falta el repositorio")?;
    Ok((a.into(), b.into()))
}

impl Biblioteca {
    pub fn anadir_url(&mut self, url: &str) -> Result<&Entrada, String> {
        let r = crate::origen::repositorio(url)?;
        let base = r.id();
        if self
            .entradas
            .iter()
            .any(|e| crate::origen::identidad_enlace(&e.url).as_deref() == Some(&r.identidad()))
        {
            return Err(format!("{base} ya está en la biblioteca"));
        }
        let mut id = base.clone();
        let mut n = 2;
        while self.entradas.iter().any(|e| e.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.entradas.push(Entrada {
            id,
            nombre: r.nombre().into(),
            url: r.url(),
            perfil: None,
            verificado: false,
            favorito: false,
        });
        Ok(self.entradas.last().expect("recién añadida"))
    }

    /// Siguiente escritorio en orden circular entre los verificados y con perfil.
    pub fn siguiente(&self) -> Option<&Entrada> {
        let aptos: Vec<&Entrada> = self
            .entradas
            .iter()
            .filter(|e| e.verificado && e.perfil.is_some())
            .collect();
        if aptos.is_empty() {
            return None;
        }
        let pos = self
            .ultimo
            .as_ref()
            .and_then(|u| aptos.iter().position(|e| &e.id == u));
        Some(match pos {
            Some(i) => aptos[(i + 1) % aptos.len()],
            None => aptos[0],
        })
    }
}

pub fn ruta_datos() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("gea").join("biblioteca.json")
}

pub fn cargar(ruta: &Path) -> Result<Biblioteca, String> {
    if !ruta.exists() {
        return Ok(Biblioteca::default());
    }
    let t = fs::read_to_string(ruta).map_err(|e| e.to_string())?;
    serde_json::from_str(&t).map_err(|e| format!("biblioteca ilegible: {e}"))
}

pub fn guardar(ruta: &Path, b: &Biblioteca) -> Result<(), String> {
    guardar_json(ruta, b)
}

/// Escritura atómica: no deja truncado el catálogo si se interrumpe el proceso.
pub fn guardar_json<T: Serialize>(ruta: &Path, valor: &T) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let padre = ruta.parent().ok_or("sin directorio de datos")?;
    fs::create_dir_all(padre).map_err(|e| e.to_string())?;
    let temp = padre.join(format!(
        ".gea-{}-{}.tmp",
        std::process::id(),
        CONTADOR.fetch_add(1, Ordering::Relaxed)
    ));
    let resultado = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        let t = serde_json::to_vec_pretty(valor).map_err(|e| e.to_string())?;
        f.write_all(&t)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&temp, ruta).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if resultado.is_err() {
        let _ = fs::remove_file(temp);
    }
    resultado
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn entrada(id: &str, verificado: bool, perfil: Option<&str>) -> Entrada {
        Entrada {
            id: id.into(),
            nombre: id.into(),
            url: String::new(),
            perfil: perfil.map(String::from),
            verificado,
            favorito: false,
        }
    }

    #[test]
    fn url_valida_e_invalida() {
        assert_eq!(
            parsear_url_github("https://github.com/caelestia-dots/caelestia.git/").unwrap(),
            ("caelestia-dots".into(), "caelestia".into())
        );
        assert!(parsear_url_github("https://www.reddit.com/r/unixporn/x").is_err());
        assert!(parsear_url_github("https://github.com/solo-usuario").is_err());
    }

    #[test]
    fn nueva_entrada_no_participa_en_la_rotacion() {
        let mut b = Biblioteca::default();
        b.anadir_url("https://github.com/a/b").unwrap();
        assert!(b.siguiente().is_none());
        assert!(b.anadir_url("https://github.com/A/B").is_err());
    }

    #[test]
    fn rota_en_orden_y_da_la_vuelta_saltando_no_verificados() {
        let mut b = Biblioteca::default();
        b.entradas = vec![
            entrada("uno", true, Some("p1")),
            entrada("dos", false, Some("p2")),
            entrada("tres", true, Some("p3")),
        ];
        assert_eq!(b.siguiente().unwrap().id, "uno");
        b.ultimo = Some("uno".into());
        assert_eq!(b.siguiente().unwrap().id, "tres");
        b.ultimo = Some("tres".into());
        assert_eq!(b.siguiente().unwrap().id, "uno");
    }
}
