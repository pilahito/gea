//! Mascotas de escritorio (Bongo Cat y parecidas): en Windows flotan sobre todo, sin marco y
//! dejando pasar los clics. Aquí el compositor las trataría como una ventana más; estas reglas
//! les devuelven su sitio con cualquier tema.

use crate::{biblioteca, hyprlang::cadena, idioma::dos, preview, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MARCA: &str = "-- gea-mascotas";
/// Bongo Cat en Linux y con Proton.
const CONOCIDAS: &[&str] = &["BongoCat.x86_64", "steam_app_3419430"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mascotas {
    /// Clases de ventana que añade el usuario.
    pub clases: Vec<String>,
}

fn ruta() -> PathBuf {
    rutas::dir_config().join("mascotas.json")
}

fn ruta_lua() -> PathBuf {
    rutas::dir_config().join("mascotas.lua")
}

fn cargar() -> Mascotas {
    fs::read_to_string(ruta())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn clases() -> Vec<String> {
    CONOCIDAS
        .iter()
        .map(|c| c.to_string())
        .chain(cargar().clases)
        .collect()
}

/// Nombre literal dentro de una expresión regular.
fn literal(c: &str) -> String {
    c.chars()
        .flat_map(|x| {
            if x.is_alphanumeric() || x == '_' || x == '-' || x == ' ' {
                vec![x]
            } else {
                vec!['[', x, ']']
            }
        })
        .collect()
}

fn lua(clases: &[String], gea: &Path) -> String {
    let patron = format!(
        "^({})$",
        clases
            .iter()
            .map(|c| literal(c))
            .collect::<Vec<_>>()
            .join("|")
    );
    LUA.replace("@CLASES@", &cadena(&patron))
        .replace(
            "@PANTALLA@",
            &cadena(&format!("'{}' pet monitor", gea.display())),
        )
        .replace(
            "@TOCAR@",
            &cadena(dos(
                "Mascota: ya puedes pulsarla y moverla. Repite Super + Ctrl + B al terminar.",
                "Pet: you can click and move it now. Press Super + Ctrl + B again when done.",
            )),
        )
        .replace(
            "@PASAR@",
            &cadena(dos(
                "Mascota: los clics vuelven a pasar a través de ella.",
                "Pet: clicks go through it again.",
            )),
        )
}

const LUA: &str = r#"-- Mascotas de escritorio de Gea. No lo edites: se vuelve a crear.
hl.window_rule({
    match = { class = @CLASES@ },
    float = true,
    pin = true,
    no_initial_focus = true,
    focus_on_activate = false,
    decorate = false,
    border_size = 0,
    rounding = 0,
    no_shadow = true,
    no_blur = true,
    no_anim = true,
})
if hl.plugin and hl.plugin.hyprbars then
    hl.window_rule({ match = { class = @CLASES@ }, ["hyprbars:no_bar"] = true })
end
-- Sin foco, los clics llegan a lo que hay debajo.
local pasar = hl.window_rule({
    name = "gea-mascotas-pasar",
    match = { class = @CLASES@ },
    no_focus = true,
    no_follow_mouse = true,
})
pcall(hl.unbind, "SUPER + CTRL + B")
hl.bind("SUPER + CTRL + B", function()
    local si = not pasar:is_enabled()
    pasar:set_enabled(si)
    hl.notification.create({ text = si and @PASAR@ or @TOCAR@, timeout = 5000 })
end)
pcall(hl.unbind, "SUPER + SHIFT + B")
hl.bind("SUPER + SHIFT + B", hl.dsp.exec_cmd(@PANTALLA@))
"#;

/// `hyprland.lua` con la línea que carga las reglas, una sola vez.
pub fn con_linea(lua: &str) -> String {
    let mut r: String = lua
        .lines()
        .filter(|l| !l.ends_with(MARCA))
        .map(|l| format!("{l}\n"))
        .collect();
    r.push_str(&format!(
        "pcall(dofile, {}) {MARCA}\n",
        cadena(&ruta_lua().to_string_lossy())
    ));
    r
}

/// Escribe las reglas. Se hace también al poner cualquier tema.
pub fn escribir() -> Result<(), String> {
    let gea = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(rutas::dir_config()).map_err(|e| e.to_string())?;
    fs::write(ruta_lua(), lua(&clases(), &gea)).map_err(|e| e.to_string())
}

/// Las deja puestas ahora y para los próximos inicios.
pub fn activar() -> Result<(), String> {
    escribir()?;
    let p = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join(".config/hypr/hyprland.lua");
    let actual = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let nuevo = con_linea(&actual);
    if nuevo != actual {
        fs::write(&p, nuevo).map_err(|e| e.to_string())?;
    } else {
        preview::hyprland_enviar("reload")?;
    }
    crate::estilo::tras_recargar();
    Ok(())
}

fn json(orden: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(&preview::hyprland_enviar(&format!("j/{orden}"))?)
        .map_err(|e| e.to_string())
}

fn ventana(metodo: &str, dir: &str, args: &str) -> Result<(), String> {
    let r = preview::hyprland_enviar(&format!(
        "dispatch hl.dsp.window.{metodo}({{ window = {}, {args} }})",
        cadena(&format!("address:{dir}"))
    ))?;
    if r.trim() == "ok" {
        Ok(())
    } else {
        Err(r.trim().to_string())
    }
}

/// Lleva cada mascota a otra pantalla y le da todo su tamaño: el juego coloca dentro el gato.
fn colocar(siguiente: bool) -> Result<(), String> {
    let clases = clases();
    let pantallas = json("monitors")?;
    let mut p: Vec<&serde_json::Value> = pantallas.as_array().into_iter().flatten().collect();
    p.sort_by_key(|m| (m["x"].as_i64(), m["y"].as_i64()));
    if p.is_empty() {
        return Ok(());
    }
    let ventanas = json("clients")?;
    for w in ventanas.as_array().into_iter().flatten() {
        let (Some(clase), Some(dir)) = (w["class"].as_str(), w["address"].as_str()) else {
            continue;
        };
        if !clases.iter().any(|c| c == clase) {
            continue;
        }
        let ahora = p.iter().position(|m| m["id"] == w["monitor"]).unwrap_or(0);
        let m = p[if siguiente {
            (ahora + 1) % p.len()
        } else {
            ahora
        }];
        let escala = m["scale"].as_f64().unwrap_or(1.0).max(0.1);
        let lado = |k: &str| (m[k].as_f64().unwrap_or(0.0) / escala).round() as i64;
        let (mut an, mut al) = (lado("width"), lado("height"));
        if m["transform"].as_i64().unwrap_or(0) % 2 == 1 {
            std::mem::swap(&mut an, &mut al);
        }
        let (x, y) = (m["x"].as_i64().unwrap_or(0), m["y"].as_i64().unwrap_or(0));
        if w["floating"] != true {
            ventana("float", dir, "action = \"set\"")?;
        }
        if w["pinned"] == true {
            ventana("pin", dir, "action = \"unset\"")?;
        }
        let hecho = ventana(
            "move",
            dir,
            &format!(
                "monitor = {}, follow = false",
                cadena(m["name"].as_str().unwrap_or(""))
            ),
        )
        .and_then(|()| {
            ventana(
                "resize",
                dir,
                &format!("x = {an}, y = {al}, relative = false"),
            )
        })
        .and_then(|()| ventana("move", dir, &format!("x = {x}, y = {y}, relative = false")));
        // Pase lo que pase, vuelve a quedar fija sobre todos los escritorios.
        ventana("pin", dir, "action = \"set\"")?;
        hecho?;
    }
    Ok(())
}

pub fn orden(a: &[String]) -> Result<(), String> {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["on"] => {
            activar()?;
            colocar(false)
        }
        ["monitor"] => colocar(true),
        [] | ["list"] => {
            for c in clases() {
                println!("{c}");
            }
            Ok(())
        }
        ["add", resto @ ..] => {
            let c = match resto.first() {
                Some(c) => c.to_string(),
                // Sin nombre, la ventana que se está usando.
                None => json("activewindow")?["class"]
                    .as_str()
                    .filter(|c| !c.is_empty())
                    .ok_or(dos("No hay ninguna ventana activa.", "No active window."))?
                    .to_string(),
            };
            let mut m = cargar();
            if !clases().contains(&c) {
                m.clases.push(c.clone());
                biblioteca::guardar_json(&ruta(), &m)?;
            }
            activar()?;
            println!("{c}");
            Ok(())
        }
        ["remove", c] => {
            let mut m = cargar();
            m.clases.retain(|x| x != c);
            biblioteca::guardar_json(&ruta(), &m)?;
            activar()
        }
        _ => Err("gea pet <on|list|add [clase]|remove clase|monitor>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_clases_son_literales_en_la_regla() {
        let l = lua(
            &["Bongo.x86".into(), "a\"b|.*".into()],
            Path::new("/usr/bin/gea"),
        );
        assert!(l.contains("Bongo[.]x86|a["), "{l}");
        assert!(!l.contains("b|.*"));
        assert!(!l.contains('@'));
    }

    #[test]
    fn la_linea_se_pone_una_vez() {
        let uno = con_linea("a()\n");
        assert_eq!(con_linea(&uno), uno);
    }
}
