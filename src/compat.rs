//! Capa de compatibilidad de dotfiles para TitanOS.
//!
//! Detecta si una carpeta `hypr` trae el formato antiguo (`hyprland.conf`,
//! hyprlang) o el nuevo (`hyprland.lua`) y convierte SOLO el subconjunto que se
//! puede traducir sin ambigüedad. Todo lo demás se devuelve en `sin_verificar`
//! y no se simula: el perfil lo decide el usuario.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
pub enum Formato {
    Lua,
    Hyprlang,
    Vacio,
}

pub fn detectar(dir: &Path) -> Formato {
    if dir.join("hyprland.lua").is_file() {
        Formato::Lua
    } else if dir.join("hyprland.conf").is_file() {
        Formato::Hyprlang
    } else {
        Formato::Vacio
    }
}

#[derive(Debug, Default)]
pub struct Resultado {
    /// Código Lua generado (solo lo traducido con seguridad).
    pub lua: String,
    /// Líneas que no se tradujeron, con el motivo. Nunca se inventan.
    pub sin_verificar: Vec<String>,
    pub traducidas: usize,
}

fn es_numero(v: &str) -> bool {
    v.parse::<i64>().is_ok() || v.parse::<f64>().is_ok()
}

fn valor_lua(v: &str) -> Option<String> {
    match v {
        "true" | "yes" | "on" => Some("true".into()),
        "false" | "no" | "off" => Some("false".into()),
        _ if es_numero(v) => Some(v.to_string()),
        _ => None, // colores, cadenas, listas: no se adivinan
    }
}

/// Convierte el texto de un `hyprland.conf` al subconjunto seguro de Lua.
pub fn convertir(texto: &str) -> Resultado {
    let mut res = Resultado::default();
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut pila: Vec<String> = Vec::new();
    let mut secciones: Vec<(Vec<String>, String, String)> = Vec::new();
    let mut monitores: Vec<String> = Vec::new();

    for (n, cruda) in texto.lines().enumerate() {
        let linea = cruda.split('#').next().unwrap_or("").trim();
        if linea.is_empty() {
            continue;
        }
        let num = n + 1;
        if let Some(nombre) = linea.strip_suffix('{') {
            pila.push(nombre.trim().to_string());
            continue;
        }
        if linea == "}" {
            pila.pop();
            continue;
        }
        let Some((k, v)) = linea.split_once('=') else {
            res.sin_verificar
                .push(format!("línea {num}: sin formato clave=valor: {linea}"));
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if let Some(nombre) = k.strip_prefix('$') {
            vars.insert(nombre.to_string(), v.to_string());
            continue;
        }
        if !pila.is_empty() {
            let mut val = v.to_string();
            if let Some(nombre) = val.strip_prefix('$') {
                match vars.get(nombre) {
                    Some(r) => val = r.clone(),
                    None => {
                        res.sin_verificar
                            .push(format!("línea {num}: variable ${nombre} sin definir"));
                        continue;
                    }
                }
            }
            match valor_lua(&val) {
                Some(l) => secciones.push((pila.clone(), k.to_string(), l)),
                None => res.sin_verificar.push(format!(
                    "línea {num}: {}:{k} = {val} (tipo de valor sin verificar)",
                    pila.join(":")
                )),
            }
            continue;
        }
        if k == "monitor" {
            let p: Vec<&str> = v.split(',').map(str::trim).collect();
            if p.len() == 4 && p[3].parse::<f64>().is_ok() {
                monitores.push(format!(
                    "hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"{}\", scale = {} }})",
                    p[0], p[1], p[2], p[3]
                ));
            } else {
                res.sin_verificar
                    .push(format!("línea {num}: monitor con formato no estándar: {v}"));
            }
            continue;
        }
        res.sin_verificar.push(format!(
            "línea {num}: «{k}» (binds, reglas, exec, env, etc.) requiere revisión manual"
        ));
    }

    res.lua.push_str("-- Generado por TitanOS (capa de compatibilidad). Solo contiene lo traducido con seguridad.\n");
    for m in &monitores {
        res.lua.push_str(m);
        res.lua.push('\n');
        res.traducidas += 1;
    }
    // Agrupa por sección de primer nivel: hl.config({ seccion = { clave = valor } })
    let mut por_seccion: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (ruta, k, v) in secciones {
        if ruta.len() != 1 {
            res.sin_verificar.push(format!(
                "sección anidada {}:{k} sin verificar",
                ruta.join(":")
            ));
            continue;
        }
        let s = ruta[0].clone();
        match por_seccion.iter_mut().find(|(n, _)| *n == s) {
            Some((_, v2)) => v2.push((k, v)),
            None => por_seccion.push((s, vec![(k, v)])),
        }
        res.traducidas += 1;
    }
    for (s, pares) in por_seccion {
        res.lua.push_str(&format!("hl.config({{ {s} = {{\n"));
        for (k, v) in pares {
            res.lua.push_str(&format!("    {k} = {v},\n"));
        }
        res.lua.push_str("} })\n");
    }
    res
}

/// Valida un directorio `hypr` con Hyprland en un HOME de prueba (nunca la sesión real).
pub fn validar(dir_hypr: &Path) -> Result<bool, String> {
    let base = std::env::temp_dir().join(format!("titanos-compat-{}", std::process::id()));
    let destino: PathBuf = base.join(".config").join("hypr");
    fs::create_dir_all(&destino).map_err(|e| e.to_string())?;
    copiar(dir_hypr, &destino).map_err(|e| e.to_string())?;
    let salida = Command::new("Hyprland")
        .arg("--verify-config")
        .env("HOME", &base)
        .env("XDG_CONFIG_HOME", base.join(".config"))
        .output()
        .map_err(|e| format!("no se pudo ejecutar Hyprland: {e}"))?;
    let _ = fs::remove_dir_all(&base);
    Ok(salida.status.success() && String::from_utf8_lossy(&salida.stdout).contains("config ok"))
}

fn copiar(origen: &Path, destino: &Path) -> std::io::Result<()> {
    for entrada in fs::read_dir(origen)? {
        let e = entrada?;
        let ruta = e.path();
        let d = destino.join(e.file_name());
        if ruta.is_dir() {
            fs::create_dir_all(&d)?;
            copiar(&ruta, &d)?;
        } else {
            fs::copy(&ruta, &d)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn traduce_lo_seguro_y_marca_el_resto() {
        let r = convertir(
            "$gap = 5\nmonitor=DP-1,2560x1440@144,1920x0,1\ngeneral {\n  gaps_in = $gap\n  border_size = 2\n  col.active_border = rgba(33ccffee)\n}\nbind = SUPER, Q, killactive\n",
        );
        assert!(r.lua.contains("gaps_in = 5"));
        assert!(r.lua.contains("hl.monitor"));
        assert!(r
            .sin_verificar
            .iter()
            .any(|l| l.contains("col.active_border")));
        assert!(r.sin_verificar.iter().any(|l| l.contains("bind")));
    }
}
