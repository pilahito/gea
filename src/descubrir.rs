//! Descubrimiento de escritorios: cada «Recargar» trae la página siguiente de la búsqueda de
//! GitHub, sin repetir lo ya visto ni lo que ya está en la biblioteca. Un favorito pasa a la
//! biblioteca (no verificado: no rota hasta que el usuario lo apruebe).

use crate::biblioteca::{Biblioteca, Entrada};
use serde_json::Value;
use std::collections::HashSet;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Candidato {
    pub id: String,
    pub nombre_completo: String,
    pub url: String,
    pub descripcion: String,
    pub estrellas: u64,
    pub licencia: Option<String>,
    #[serde(default)]
    pub preview_url: Option<String>,
}

pub fn parsear_busqueda(json: &str) -> Result<Vec<Candidato>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let items = v["items"].as_array().ok_or_else(|| {
        v["message"]
            .as_str()
            .unwrap_or("respuesta sin resultados")
            .to_string()
    })?;
    Ok(items
        .iter()
        .filter(|i| !i["archived"].as_bool().unwrap_or(false))
        .filter_map(|i| {
            let nombre = i["full_name"].as_str()?;
            Some(Candidato {
                id: nombre.replace('/', "-").to_lowercase(),
                nombre_completo: nombre.to_string(),
                url: i["html_url"].as_str()?.to_string(),
                descripcion: i["description"].as_str().unwrap_or("").to_string(),
                estrellas: i["stargazers_count"].as_u64().unwrap_or(0),
                licencia: i["license"]["spdx_id"].as_str().map(String::from),
                preview_url: None,
            })
        })
        .collect())
}

pub struct Descubridor {
    consulta: String,
    pagina: u32,
    vistos: HashSet<String>,
}

impl Descubridor {
    pub fn nuevo(consulta: &str) -> Result<Self, String> {
        let ok = !consulta.trim().is_empty()
            && consulta
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'));
        if !ok {
            return Err("la búsqueda solo admite letras, números, espacios, _ . -".into());
        }
        Ok(Self {
            consulta: consulta.trim().replace(' ', "+"),
            pagina: 0,
            vistos: HashSet::new(),
        })
    }

    fn url_siguiente(&self) -> String {
        format!(
            "https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page=24&page={}",
            self.consulta,
            self.pagina + 1
        )
    }

    /// «Recargar»: trae la página siguiente y devuelve solo lo nuevo.
    pub fn recargar<F>(&mut self, lib: &Biblioteca, buscar: F) -> Result<Vec<Candidato>, String>
    where
        F: FnOnce(&str) -> Result<String, String>,
    {
        let cuerpo = buscar(&self.url_siguiente())?;
        let encontrados = parsear_busqueda(&cuerpo)?;
        self.pagina += 1;
        let mut nuevos = Vec::new();
        for c in encontrados {
            if self.vistos.contains(&c.id) || lib.entradas.iter().any(|e| e.id == c.id) {
                continue;
            }
            self.vistos.insert(c.id.clone());
            nuevos.push(c);
        }
        Ok(nuevos)
    }
}

/// Pasa un candidato a favorito: entra en la biblioteca como no verificado.
pub fn marcar_favorito(lib: &mut Biblioteca, c: &Candidato) -> Result<(), String> {
    lib.anadir_url(&c.url)?;
    let e: &mut Entrada = lib
        .entradas
        .last_mut()
        .ok_or_else(|| "No se pudo marcar el favorito.".to_string())?;
    e.favorito = true;
    Ok(())
}

/// Petición real con curl (ya instalado). Sin clave; GitHub limita las búsquedas sin autenticar.
pub fn buscar_con_curl(url: &str) -> Result<String, String> {
    solicitar(&crate::proveedores::Peticion {
        url: url.into(),
        json: None,
    })
}
pub fn solicitar(p: &crate::proveedores::Peticion) -> Result<String, String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "--disable",
        "-fsS",
        "--proto",
        "=https",
        "--connect-timeout",
        "6",
        "--max-time",
        "15",
        "--max-filesize",
        "8388608",
        "-H",
        "User-Agent: Gea/0.1 (catalog discovery)",
        "-H",
        "Accept: application/json, application/xml",
    ]);
    if let Some(j) = &p.json {
        cmd.args(["-H", "Content-Type: application/json", "--data-raw", j]);
    }
    let s = cmd
        .args(["--", &p.url])
        .output()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;
    if !s.status.success() {
        return Err(String::from_utf8_lossy(&s.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&s.stdout).into_owned())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MUESTRA: &str = r#"{"items":[
      {"full_name":"end-4/dots-hyprland","html_url":"https://github.com/end-4/dots-hyprland","description":"Usability-first dotfiles","stargazers_count":16906,"archived":false,"license":{"spdx_id":"GPL-3.0"}},
      {"full_name":"viejo/abandonado","html_url":"https://github.com/viejo/abandonado","description":null,"stargazers_count":5,"archived":true,"license":null},
      {"full_name":"otro/tema","html_url":"https://github.com/otro/tema","description":"Tema","stargazers_count":10,"archived":false,"license":null}
    ]}"#;

    #[test]
    fn parsea_y_descarta_archivados() {
        let r = parsear_busqueda(MUESTRA).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].licencia.as_deref(), Some("GPL-3.0"));
        assert_eq!(r[1].licencia, None);
    }

    #[test]
    fn recargar_avanza_de_pagina_y_no_repite() {
        let mut lib = Biblioteca::default();
        lib.anadir_url("https://github.com/otro/tema").unwrap();
        let mut d = Descubridor::nuevo("hyprland dotfiles").unwrap();
        let primera = d.recargar(&lib, |u| {
            assert!(u.ends_with("page=1") && u.contains("q=hyprland+dotfiles"));
            Ok(MUESTRA.to_string())
        });
        let primera = primera.unwrap();
        assert_eq!(primera.len(), 1); // "otro/tema" ya está en la biblioteca
        let segunda = d.recargar(&lib, |u| {
            assert!(u.ends_with("page=2"));
            Ok(MUESTRA.to_string())
        });
        assert!(segunda.unwrap().is_empty()); // todo visto
    }

    #[test]
    fn favorito_entra_sin_verificar_y_sin_rotar() {
        let mut lib = Biblioteca::default();
        let c = &parsear_busqueda(MUESTRA).unwrap()[0];
        marcar_favorito(&mut lib, c).unwrap();
        assert!(lib.entradas[0].favorito && !lib.entradas[0].verificado);
        assert!(lib.siguiente().is_none());
    }

    #[test]
    fn busqueda_con_caracteres_raros_se_rechaza() {
        assert!(Descubridor::nuevo("a&b=c").is_err());
        assert!(Descubridor::nuevo("   ").is_err());
    }
}
