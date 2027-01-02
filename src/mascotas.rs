//! Mascotas de escritorio (Bongo Cat y parecidas): en Windows flotan sobre todo, sin marco y
//! dejando pasar los clics. Aquí el compositor las trataría como una ventana más; estas reglas
//! les devuelven su sitio con cualquier tema.

use crate::{biblioteca, hyprlang::cadena, idioma::dos, preview, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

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
            "@VIGILA@",
            &cadena(&format!("'{}' pet watch", gea.display())),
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
    -- Pasar el ratón por encima no le da el teclado: se sigue escribiendo donde se estaba.
    no_follow_mouse = true,
})
if hl.plugin and hl.plugin.hyprbars then
    hl.window_rule({ match = { class = @CLASES@ }, ["hyprbars:no_bar"] = true })
end
-- Hyprland da por suyo todo el rectángulo de una ventana fijada, aunque solo pida el trozo del
-- dibujo: sin esto taparía la pantalla entera. `gea pet watch` lo quita mientras el ratón está
-- encima de la mascota.
hl.window_rule({ match = { class = @CLASES@ }, no_focus = true })
hl.on("hyprland.start", function() hl.exec_cmd(@VIGILA@) end)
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
    if cfg!(test) {
        return Ok(()); // Las pruebas no tocan los ajustes de quien las ejecuta.
    }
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

/// Trozos de la mascota que quieren el ratón, en coordenadas de la pantalla.
type Zona = Vec<(i32, i32, i32, i32)>;

fn dentro(z: &Zona, (x, y): (i32, i32), margen: i32) -> bool {
    z.iter().any(|(zx, zy, an, al)| {
        x >= zx - margen && x < zx + an + margen && y >= zy - margen && y < zy + al + margen
    })
}

/// Ventanas X11 por su clase, para leer la zona de clic que pide cada una.
struct Equis {
    con: x11rb::rust_connection::RustConnection,
    raiz: u32,
}

impl Equis {
    fn abrir() -> Option<Self> {
        let (con, n) = x11rb::connect(None).ok()?;
        let raiz = con.setup().roots.get(n)?.root;
        Some(Equis { con, raiz })
    }

    fn buscar(&self, clase: &str) -> Option<u32> {
        let mut cola = vec![(self.raiz, 0)];
        while let Some((w, nivel)) = cola.pop() {
            let c = self
                .con
                .get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
                .ok()
                .and_then(|r| r.reply().ok())
                .map(|r| r.value)
                .unwrap_or_default();
            if c.split(|b| *b == 0).nth(1) == Some(clase.as_bytes()) {
                return Some(w);
            }
            if nivel < 2 {
                if let Some(t) = self.con.query_tree(w).ok().and_then(|r| r.reply().ok()) {
                    cola.extend(t.children.into_iter().map(|h| (h, nivel + 1)));
                }
            }
        }
        None
    }

    fn zona(&self, w: u32, (ox, oy): (i32, i32)) -> Option<Zona> {
        let r = self
            .con
            .shape_get_rectangles(w, shape::SK::INPUT)
            .ok()?
            .reply()
            .ok()?;
        Some(
            r.rectangles
                .iter()
                .map(|q| {
                    (
                        ox + i32::from(q.x),
                        oy + i32::from(q.y),
                        i32::from(q.width),
                        i32::from(q.height),
                    )
                })
                .collect(),
        )
    }
}

fn no_focus(dir: &str, si: bool) {
    let _ = ventana(
        "set_prop",
        dir,
        &format!("prop = \"no_focus\", value = \"{}\"", u8::from(si)),
    );
}

fn raton() -> Option<(i32, i32)> {
    let t = preview::hyprland_enviar("cursorpos").ok()?;
    let (x, y) = t.trim().split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

struct Vista {
    dir: String,
    x11: u32,
    origen: (i32, i32),
    tocable: bool,
    fuera: u8,
}

/// Hyprland lleva el ratón al centro de la ventana que recibe el teclado: se deja donde estaba.
fn devolver_teclado(dir: &str) -> String {
    format!(
        "eval local p = hl.get_cursor_pos(); hl.dispatch(hl.dsp.focus({{ window = {} }})); if p then hl.dispatch(hl.dsp.cursor.move({{ x = p.x, y = p.y }})) end",
        cadena(&format!("address:{dir}"))
    )
}

/// Si la ventana sigue en un escritorio visible; si no, darle el teclado cambiaría de escritorio.
fn a_la_vista(dir: &str) -> bool {
    let (Ok(v), Ok(m)) = (json("clients"), json("monitors")) else {
        return false;
    };
    let Some(ws) = v
        .as_array()
        .into_iter()
        .flatten()
        .find(|w| w["address"] == dir)
        .map(|w| w["workspace"].clone())
    else {
        return false;
    };
    m.as_array().into_iter().flatten().any(|m| {
        [&m["activeWorkspace"], &m["specialWorkspace"]]
            .iter()
            .any(|a| a["name"] == ws["name"])
    })
}

/// Vigila las mascotas mientras dure la sesión: cada una se puede tocar solo donde se ve.
fn vigilar() -> Result<(), String> {
    use std::time::Duration;
    // Uno solo por sesión.
    let cerrojo =
        fs::File::create(rutas::dir_cache().join("mascotas.lock")).map_err(|e| e.to_string())?;
    if cerrojo.try_lock().is_err() {
        return Ok(());
    }
    let (mut vistas, mut vuelta): (Vec<Vista>, u32) = (Vec::new(), 0);
    let mut x: Option<Equis> = None;
    let mut antes: Option<String> = None;
    loop {
        if preview::ruta_socket_hyprland().is_none() {
            return Ok(());
        }
        // Cada tres segundos se mira si hay mascotas nuevas o si se han movido de pantalla.
        if vistas.is_empty() || vuelta % 40 == 0 {
            let clases = clases();
            let lista = json("clients").unwrap_or_default();
            let mut nuevas = Vec::new();
            for w in lista.as_array().into_iter().flatten() {
                let (Some(c), Some(dir)) = (w["class"].as_str(), w["address"].as_str()) else {
                    continue;
                };
                if w["xwayland"] != true || !clases.iter().any(|k| k == c) {
                    continue;
                }
                let origen = (
                    w["at"][0].as_i64().unwrap_or(0) as i32,
                    w["at"][1].as_i64().unwrap_or(0) as i32,
                );
                if let Some(mut v) = vistas
                    .iter()
                    .position(|v| v.dir == dir)
                    .map(|i| vistas.swap_remove(i))
                {
                    v.origen = origen;
                    nuevas.push(v);
                    continue;
                }
                if x.is_none() {
                    x = Equis::abrir();
                }
                if let Some(id) = x.as_ref().and_then(|x| x.buscar(c)) {
                    no_focus(dir, true);
                    nuevas.push(Vista {
                        dir: dir.into(),
                        x11: id,
                        origen,
                        tocable: false,
                        fuera: 0,
                    });
                }
            }
            vistas = nuevas;
        }
        vuelta = vuelta.wrapping_add(1);
        if vistas.is_empty() {
            x = None;
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        if let (Some(p), Some(con)) = (raton(), x.as_ref()) {
            for v in &mut vistas {
                // Al arrastrarla va un poco por detrás del ratón: margen y calma antes de soltarla.
                let z = con.zona(v.x11, v.origen).unwrap_or_default();
                if dentro(&z, p, if v.tocable { 30 } else { 0 }) {
                    v.fuera = 0;
                    if !v.tocable {
                        v.tocable = true;
                        antes = json("activewindow")
                            .ok()
                            .and_then(|a| a["address"].as_str().map(str::to_string))
                            .filter(|a| *a != v.dir);
                        no_focus(&v.dir, false);
                    }
                } else if v.tocable {
                    v.fuera += 1;
                    if v.fuera >= 4 {
                        v.tocable = false;
                        v.fuera = 0;
                        // Lo que se escriba vuelve a donde se estaba escribiendo.
                        let activa = json("activewindow").unwrap_or_default();
                        no_focus(&v.dir, true);
                        if activa["address"].as_str() == Some(v.dir.as_str()) {
                            if let Some(a) = antes.as_deref().filter(|a| a_la_vista(a)) {
                                let _ = preview::hyprland_enviar(&devolver_teclado(a));
                            }
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(75));
    }
}

/// Lo arranca aparte; si ya había uno, el nuevo se va solo.
fn lanzar_vigilante() {
    if let Ok(gea) = std::env::current_exe() {
        let _ = std::process::Command::new("setsid")
            .arg("-f")
            .arg(gea)
            .args(["pet", "watch"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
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
            colocar(false)?;
            lanzar_vigilante();
            Ok(())
        }
        ["monitor"] => colocar(true),
        ["watch"] => vigilar(),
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
    fn solo_se_toca_donde_esta_el_dibujo() {
        let z = vec![(1799, 840, 129, 129)];
        assert!(dentro(&z, (1850, 900), 0));
        assert!(
            !dentro(&z, (1843, 84), 0),
            "el botón de otra ventana queda libre"
        );
        assert!(!dentro(&z, (1780, 900), 0) && dentro(&z, (1780, 900), 30));
        assert!(!dentro(&Vec::new(), (0, 0), 30));
    }

    #[test]
    fn el_raton_no_salta_al_devolver_el_teclado() {
        let o = devolver_teclado("0x1");
        let (lee, foco, mueve) = (
            o.find("get_cursor_pos").unwrap(),
            o.find("address:0x1").unwrap(),
            o.find("cursor.move").unwrap(),
        );
        assert!(lee < foco && foco < mueve);
    }

    #[test]
    fn la_linea_se_pone_una_vez() {
        let uno = con_linea("a()\n");
        assert_eq!(con_linea(&uno), uno);
    }
}
