//! Tu estilo por encima de cualquier tema: huecos, esquinas, transparencias y colores sacados del
//! fondo de pantalla. Se ve al momento, sobrevive al reinicio y te sigue al cambiar de tema.

use crate::{
    biblioteca, decoracion, fondos, fondos::ItemFondo, hyprlang::cadena, idioma::dos, preview,
    rutas,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const QML: &str = include_str!("../assets/panel.qml");
/// Marca de la línea que se añade a `hyprland.lua`.
const MARCA: &str = "-- gea-estilo";

/// Lo que no se ha tocado queda en `None`: manda el tema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Estilo {
    pub huecos: Option<u16>,
    pub margen: Option<u16>,
    pub borde: Option<u16>,
    pub esquinas: Option<u16>,
    /// Opacidad de las ventanas sin foco, en tanto por ciento.
    pub inactivas: Option<u16>,
    pub desenfoque: Option<u16>,
    pub animaciones: Option<bool>,
    pub sombras: Option<bool>,
    /// Sacar los colores del fondo al cambiarlo.
    pub colores_del_fondo: bool,
    pub colores: Option<Colores>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Colores {
    pub fondo: String,
    pub panel: String,
    pub acento: String,
    pub texto: String,
}

impl Default for Estilo {
    fn default() -> Self {
        Estilo {
            huecos: None,
            margen: None,
            borde: None,
            esquinas: None,
            inactivas: None,
            desenfoque: None,
            animaciones: None,
            sombras: None,
            colores_del_fondo: true,
            colores: None,
        }
    }
}

fn ruta() -> PathBuf {
    rutas::dir_config().join("estilo.json")
}

pub fn ruta_lua() -> PathBuf {
    rutas::dir_config().join("estilo.lua")
}

pub fn cargar() -> Estilo {
    fs::read_to_string(ruta())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Cada ajuste: clave, opción de Hyprland y límites.
const NUMEROS: &[(&str, &str, u16, u16)] = &[
    ("huecos", "general:gaps_in", 0, 40),
    ("margen", "general:gaps_out", 0, 80),
    ("borde", "general:border_size", 0, 10),
    ("esquinas", "decoration:rounding", 0, 40),
    ("inactivas", "decoration:inactive_opacity", 30, 100),
    ("desenfoque", "decoration:blur:size", 0, 20),
];

fn rgb(c: &str) -> String {
    format!("rgb({})", c.trim_start_matches('#'))
}

impl Estilo {
    fn numero(&mut self, clave: &str) -> Option<&mut Option<u16>> {
        Some(match clave {
            "huecos" => &mut self.huecos,
            "margen" => &mut self.margen,
            "borde" => &mut self.borde,
            "esquinas" => &mut self.esquinas,
            "inactivas" => &mut self.inactivas,
            "desenfoque" => &mut self.desenfoque,
            _ => return None,
        })
    }

    pub fn poner(&mut self, clave: &str, valor: u16) -> Result<(), String> {
        if let Some((_, _, min, max)) = NUMEROS.iter().find(|(c, ..)| *c == clave) {
            if let Some(n) = self.numero(clave) {
                *n = Some(valor.clamp(*min, *max));
            }
            return Ok(());
        }
        match clave {
            "animaciones" => self.animaciones = Some(valor != 0),
            "sombras" => self.sombras = Some(valor != 0),
            "colores_del_fondo" => {
                self.colores_del_fondo = valor != 0;
                if valor == 0 {
                    self.colores = None;
                }
            }
            _ => return Err(format!("{clave}?")),
        }
        Ok(())
    }

    /// Lua que aplica solo lo que se ha tocado.
    pub fn lua(&self) -> String {
        let mut s = String::from("-- Tu estilo de Gea. No lo edites: se vuelve a crear.\n");
        let mut config = |t: String| s.push_str(&format!("hl.config({{ {t} }})\n"));
        if let Some(v) = self.huecos {
            config(format!("general = {{ gaps_in = {v} }}"));
        }
        if let Some(v) = self.margen {
            config(format!("general = {{ gaps_out = {v} }}"));
        }
        if let Some(v) = self.borde {
            config(format!("general = {{ border_size = {v} }}"));
        }
        if let Some(v) = self.esquinas {
            config(format!("decoration = {{ rounding = {v} }}"));
        }
        if let Some(v) = self.inactivas {
            config(format!(
                "decoration = {{ inactive_opacity = {:.2} }}",
                f32::from(v) / 100.0
            ));
        }
        if let Some(v) = self.desenfoque {
            config(format!(
                "decoration = {{ blur = {{ enabled = {}, size = {} }} }}",
                v > 0,
                v.max(1)
            ));
        }
        if let Some(v) = self.animaciones {
            config(format!("animations = {{ enabled = {v} }}"));
        }
        if let Some(v) = self.sombras {
            config(format!("decoration = {{ shadow = {{ enabled = {v} }} }}"));
        }
        if let Some(c) = &self.colores {
            config(format!(
                "general = {{ col = {{ active_border = {}, inactive_border = {} }} }}",
                cadena(&rgb(&c.acento)),
                cadena(&rgb(&c.panel))
            ));
            s.push_str(&format!(
                "if hl.plugin and hl.plugin.hyprbars then hl.config({{ plugin = {{ hyprbars = {{ bar_color = {}, col = {{ text = {} }} }} }} }}) end\n",
                cadena(&rgb(&c.fondo)),
                cadena(&rgb(&c.texto))
            ));
        }
        s
    }
}

/// `hyprland.lua` con la línea que carga el estilo, una sola vez y al final.
pub fn con_linea(lua: &str, activo: bool) -> String {
    let mut r: String = lua
        .lines()
        .filter(|l| !l.ends_with(MARCA))
        .map(|l| format!("{l}\n"))
        .collect();
    if activo {
        r.push_str(&format!(
            "pcall(dofile, {}); hl.on(\"hyprland.start\", function() hl.exec_cmd({}) end) {MARCA}\n",
            cadena(&ruta_lua().to_string_lossy()),
            // Algunos shells ponen sus valores al arrancar: los del usuario van después.
            cadena(&format!("sleep 12; '{}' style apply", gea().display()))
        ));
    }
    r
}

fn gea() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("gea"))
}

/// Al recargar Hyprland se pierde lo que el shell del tema había puesto en marcha.
pub fn tras_recargar() {
    std::thread::sleep(std::time::Duration::from_millis(600));
    if let Some(bin) = alpora() {
        let _ = Command::new(bin).arg("init").stdin(Stdio::null()).output();
    }
}

fn hyprland_lua() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/hypr/hyprland.lua")
}

/// Guarda el estilo, lo enseña ya y lo deja puesto para los próximos inicios.
pub fn guardar(e: &Estilo) -> Result<(), String> {
    biblioteca::guardar_json(&ruta(), e)?;
    fs::write(ruta_lua(), e.lua()).map_err(|x| x.to_string())?;
    let principal = hyprland_lua();
    if let Ok(actual) = fs::read_to_string(&principal) {
        let nuevo = con_linea(&actual, true);
        if nuevo != actual {
            // Hyprland recarga solo al cambiar su archivo.
            fs::write(&principal, nuevo).map_err(|x| x.to_string())?;
            tras_recargar();
        }
    }
    en_vivo()
}

fn en_vivo() -> Result<(), String> {
    if preview::ruta_socket_hyprland().is_none() {
        return Ok(());
    }
    let r = preview::hyprland_enviar(&format!(
        "eval dofile({})",
        cadena(&ruta_lua().to_string_lossy())
    ))?;
    if r.trim() == "ok" {
        Ok(())
    } else {
        Err(r.trim().to_string())
    }
}

/// Vuelve a lo que diga el tema.
pub fn restablecer() -> Result<(), String> {
    guardar(&Estilo::default())?;
    if preview::ruta_socket_hyprland().is_some() {
        preview::hyprland_enviar("reload")?;
        tras_recargar();
    }
    Ok(())
}

/// ¿Hay algo que deba seguir al usuario cuando pone otro tema?
pub fn sigue_al_tema() -> bool {
    Estilo {
        colores: None,
        ..cargar()
    } != Estilo::default()
}

/// Un tema nuevo trae su fondo: los colores sacados del anterior ya no valen.
pub fn olvidar_colores() {
    let mut e = cargar();
    if e.colores.take().is_some() && biblioteca::guardar_json(&ruta(), &e).is_ok() {
        let _ = fs::write(ruta_lua(), e.lua());
    }
}

/// Atajos del panel, para la capa de Gea.
pub fn lua_atajos(gea: &Path) -> String {
    [("SUPER + W", "fondos"), ("SUPER + comma", "estilo")]
        .iter()
        .map(|(tecla, parte)| {
            format!(
                "pcall(hl.unbind, \"{tecla}\")\nhl.bind(\"{tecla}\", hl.dsp.exec_cmd({}))\n",
                cadena(&format!("'{}' style panel {parte}", gea.display()))
            )
        })
        .collect()
}

pub fn panel_disponible() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("quickshell").is_file()))
}

pub fn orden(a: &[String]) -> Result<(), String> {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] | ["panel"] => panel("fondos"),
        ["panel", parte] => panel(parte),
        ["get"] => {
            println!("{}", actual_json());
            Ok(())
        }
        ["set", clave, valor] => {
            let v = valor.parse().map_err(|_| format!("{valor}?"))?;
            let mut e = cargar();
            e.poner(clave, v)?;
            guardar(&e)
        }
        ["windows"] => {
            let v: Vec<_> = crate::ventanas::listar()?
                .into_iter()
                .filter(crate::ventanas::Ventana::minimizada)
                .map(|v| serde_json::json!({"dir": v.address, "app": v.class, "titulo": v.title}))
                .collect();
            println!("{}", serde_json::Value::from(v));
            Ok(())
        }
        ["window", dir] => {
            crate::ventanas::ejecutar(dir, crate::ventanas::Accion::Restaurar)?;
            preview::hyprland_enviar(&format!(
                "dispatch hl.dsp.focus({{ window = {} }})",
                cadena(&format!("address:{dir}"))
            ))
            .map(|_| ())
        }
        ["walls"] => {
            listar();
            Ok(())
        }
        ["wall", ruta] => poner_fondo(Path::new(ruta)),
        ["reset"] => restablecer(),
        ["apply"] => en_vivo(),
        _ => Err("gea style <panel [fondos|estilo|ventanas] | get | set <nombre> <n> | walls | wall <ruta> | windows | window <dirección> | reset>".into()),
    }
}

fn opcion(nombre: &str) -> Option<f64> {
    let v: serde_json::Value =
        serde_json::from_str(&preview::hyprland_enviar(&format!("j/getoption {nombre}")).ok()?)
            .ok()?;
    if let Some(b) = v["bool"].as_bool() {
        return Some(f64::from(u8::from(b)));
    }
    v["int"]
        .as_f64()
        .or_else(|| v["float"].as_f64())
        .or_else(|| v["css"].as_str()?.split_whitespace().next()?.parse().ok())
}

/// Valores en uso (los tuyos o los del tema) y colores, para el panel.
pub fn actual_json() -> String {
    let e = cargar();
    let mut m = serde_json::Map::new();
    for (clave, hypr, min, max) in NUMEROS {
        let escala = if *clave == "inactivas" { 100.0 } else { 1.0 };
        let mut v = opcion(hypr).map_or(f64::from(*min), |v| v * escala);
        if *clave == "desenfoque" && opcion("decoration:blur:enabled") == Some(0.0) {
            v = 0.0;
        }
        m.insert(
            (*clave).into(),
            serde_json::json!({"v": v.round(), "min": min, "max": max}),
        );
    }
    let si = |o: &str| opcion(o).unwrap_or(1.0) != 0.0;
    m.insert("animaciones".into(), si("animations:enabled").into());
    m.insert("sombras".into(), si("decoration:shadow:enabled").into());
    m.insert("colores_del_fondo".into(), e.colores_del_fondo.into());
    m.insert(
        "colores".into(),
        serde_json::to_value(e.colores).unwrap_or_default(),
    );
    serde_json::Value::Object(m).to_string()
}

// ---------- fondo y colores ----------

/// El tono que más destaca de la imagen, no el promedio: un cielo gris con flores rosas da rosa.
fn tono_vivo(img: &image::RgbImage) -> Option<crate::paleta::Rgb> {
    let mut peso = [0f32; 24];
    let mut sat = [0f32; 24];
    for p in img.pixels().step_by(3) {
        let [r, g, b] = p.0.map(|c| f32::from(c) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        if max < 0.15 || d < 0.08 {
            continue;
        }
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        let i = ((h * 4.0) as usize).min(23);
        peso[i] += d;
        sat[i] += d * d / max;
    }
    // Cada tono suma a sus vecinos, para no partir un color en dos.
    let (i, total) = (0..24)
        .map(|i| {
            (
                i,
                peso[i] + 0.5 * (peso[(i + 1) % 24] + peso[(i + 23) % 24]),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if total <= 0.0 || peso[i] <= 0.0 {
        return None;
    }
    let s = (sat[i] / peso[i]).clamp(0.32, 0.55);
    let h = (i as f32 + 0.5) / 4.0;
    let canal = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        let v = 0.9 - 0.9 * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (v * 255.0).round() as u8
    };
    Some(crate::paleta::Rgb(canal(5.0), canal(3.0), canal(1.0)))
}

fn paleta(img: &Path) -> Option<Colores> {
    let vivo = image::open(img)
        .ok()
        .and_then(|i| tono_vivo(&i.to_rgb8()))
        .map(|c| crate::paleta::Paleta::desde_color(c, false));
    let p = match vivo {
        Some(p) => p,
        None => crate::paleta::Paleta::desde_imagen(img).ok()?,
    };
    let p = decoracion::Paleta::desde_general(&p)?;
    Some(Colores {
        fondo: p.fondo,
        panel: p.panel,
        acento: p.acento,
        texto: p.texto,
    })
}

fn tema_de_iconos() -> Option<String> {
    let o = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()?;
    let t = String::from_utf8_lossy(&o.stdout)
        .trim()
        .trim_matches('\'')
        .to_string();
    (!t.is_empty()).then_some(t)
}

fn iconos_instalados(tema: &str) -> bool {
    let casa = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    !tema.contains('/')
        && [
            casa.join(".local/share/icons"),
            casa.join(".icons"),
            "/usr/share/icons".into(),
            "/usr/local/share/icons".into(),
        ]
        .iter()
        .any(|d| d.join(tema).join("index.theme").is_file())
}

/// Un tema puede pedir iconos que no están: saldrían cuadros vacíos. Vuelven los del usuario.
fn conservar_iconos(antes: &str) {
    let Some(ahora) = tema_de_iconos() else {
        return;
    };
    if ahora == antes || iconos_instalados(&ahora) || !iconos_instalados(antes) {
        return;
    }
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.interface", "icon-theme", antes])
        .status();
    for v in ["gtk-3.0", "gtk-4.0"] {
        let p = rutas::dir_config().with_file_name(v).join("settings.ini");
        if let Ok(t) = fs::read_to_string(&p) {
            let _ = fs::write(&p, con_iconos(&t, antes));
        }
    }
}

fn con_iconos(ini: &str, tema: &str) -> String {
    ini.lines()
        .map(|l| match l.split_once('=') {
            Some((k, _)) if k.trim() == "gtk-icon-theme-name" => {
                format!("gtk-icon-theme-name={tema}\n")
            }
            _ => format!("{l}\n"),
        })
        .collect()
}

fn colores_de_alpora() -> Option<Colores> {
    let t = fs::read_to_string(
        rutas::dir_config()
            .with_file_name("poly-shell")
            .join("appearance.json"),
    )
    .ok()?;
    colores_de(&serde_json::from_str(&t).ok()?)
}

fn colores_de(v: &serde_json::Value) -> Option<Colores> {
    let c = |k: &str| {
        let t = v["palette"][k].as_str()?;
        let hex = t.strip_prefix('#')?;
        (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_string())
    };
    Some(Colores {
        fondo: c("background")?,
        panel: c("surface")?,
        acento: c("accent")?,
        texto: c("text")?,
    })
}

/// Lanzador de Alpora en marcha: sabe recolorear toda su interfaz desde una imagen.
fn alpora() -> Option<PathBuf> {
    fs::read_dir("/proc")
        .ok()?
        .filter_map(Result::ok)
        .find_map(|e| {
            let t = fs::read(e.path().join("cmdline")).ok()?;
            let a: Vec<String> = t
                .split(|c| *c == 0)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let i = a.iter().position(|a| a.ends_with("/bin/poly-shell"))?;
            (a.get(i + 1).map(String::as_str) == Some("run")).then(|| PathBuf::from(&a[i]))
        })
}

/// Deja el fondo en manos del tema cuando sabe guardarlo; con `tenir`, recolorea su panel con
/// su propio sistema. `true` si el tema ha puesto el fondo.
fn por_el_tema(img: &Path, tenir: bool) -> bool {
    if let Some(bin) = alpora() {
        if !tenir {
            return Command::new(&bin)
                .arg("wallpaper")
                .arg(img)
                .stdin(Stdio::null())
                .output()
                .is_ok_and(|o| o.status.success());
        }
        let orden = |accion: &str, datos: serde_json::Value| {
            Command::new(&bin)
                .args(["theme", accion, &datos.to_string()])
                .stdin(Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok())
        };
        let id = orden("import", serde_json::json!({ "image": img }))
            .and_then(|v| v["imported"].as_str().map(str::to_string));
        return id.is_some_and(|id| orden("apply", serde_json::json!({ "id": id })).is_some());
    }
    // Muchos temas guardan sus plantillas de color en matugen.
    let config = rutas::dir_config()
        .with_file_name("matugen")
        .join("config.toml");
    if tenir && config.is_file() {
        let _ = Command::new("matugen")
            .arg("image")
            .arg(img)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    false
}

/// Pone un fondo y, si se quiere, tiñe con él los bordes, las barras de ventana y el panel.
pub fn poner_fondo(ruta: &Path) -> Result<(), String> {
    let cfg_ruta = fondos::ruta_config();
    let mut cfg = fondos::cargar_en(&cfg_ruta);
    let item = lista_fondos(&cfg)
        .into_iter()
        .find(|i| i.ruta == ruta)
        .ok_or_else(|| {
            dos(
                "Ese fondo no está en tus carpetas.",
                "That wallpaper is not in your folders.",
            )
            .to_string()
        })?;
    let mut e = cargar();
    let imagen = item.tipo == fondos::TipoFondo::Imagen;
    let iconos = tema_de_iconos();
    let puesto = imagen && por_el_tema(&item.ruta, e.colores_del_fondo);
    if let Some(i) = iconos {
        conservar_iconos(&i);
    }
    if puesto {
        fondos::detener_animados();
        cfg.fondo_activo = Some(item.ruta.clone());
    } else {
        fondos::aplicar_fondo(&item, &mut cfg)?;
    }
    fondos::guardar_en(&cfg_ruta, &cfg)?;
    if e.colores_del_fondo {
        // Si el tema ha elegido sus colores, los mismos: nada de dos tonos en la pantalla.
        let del_tema = puesto.then(colores_de_alpora).flatten();
        if let Some(c) = del_tema.or_else(|| fondos::miniatura(&item).and_then(|m| paleta(&m))) {
            e.colores = Some(c);
            guardar(&e)?;
        }
    }
    Ok(())
}

fn lista_fondos(cfg: &fondos::ConfigFondos) -> Vec<ItemFondo> {
    let mut dirs = fondos::carpetas_predeterminadas();
    dirs.extend(cfg.carpetas_extra.iter().cloned());
    // Los del tema en uso también cuentan.
    if let Ok(rd) = fs::read_dir(rutas::dir_datos().join("repos")) {
        dirs.extend(
            rd.filter_map(Result::ok)
                .map(|e| e.path().join("assets/wallpapers"))
                .filter(|p| p.is_dir()),
        );
    }
    fondos::escanear_fondos(&dirs)
}

/// Escribe un fondo por línea, en cuanto está lista su miniatura.
pub fn listar() {
    let cfg = fondos::cargar_en(&fondos::ruta_config());
    let mut vistos = std::collections::HashSet::new();
    for i in lista_fondos(&cfg) {
        if i.tipo == fondos::TipoFondo::EscenaWallpaperEngine || !vistos.insert(i.ruta.clone()) {
            continue;
        }
        let Some(mini) = fondos::miniatura(&i) else {
            continue;
        };
        println!(
            "{}",
            serde_json::json!({
                "nombre": i.nombre, "ruta": i.ruta, "mini": mini,
                "animado": i.tipo.es_animado(), "activo": cfg.fondo_activo.as_ref() == Some(&i.ruta)
            })
        );
    }
}

// ---------- panel ----------

/// Abre el panel en una de sus partes (`fondos` o `estilo`), o lo cierra si ya estaba.
pub fn panel(parte: &str) -> Result<(), String> {
    let d = rutas::dir_datos().join("panel");
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let qml = d.join("shell.qml");
    if fs::read_to_string(&qml).ok().as_deref() != Some(QML) {
        fs::write(&qml, QML).map_err(|e| e.to_string())?;
    }
    let abierto = Command::new("quickshell")
        .args(["ipc", "-p"])
        .arg(&d)
        .args(["call", "panel", "close"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| {
            dos(
                "Para abrir el panel instala quickshell.",
                "Install quickshell to open the panel.",
            )
            .to_string()
        })?
        .success();
    if abierto {
        return Ok(());
    }
    Command::new("setsid")
        .args(["-f", "quickshell", "-p"])
        .arg(&d)
        .env("QS_DISABLE_CRASH_HANDLER", "1")
        .env("GEA_PARTE", parte)
        .env(
            "GEA_BINARIO",
            std::env::current_exe().map_err(|e| e.to_string())?,
        )
        .env("GEA_IDIOMA", crate::idioma::idioma_interfaz().codigo())
        .env_remove(crate::relevo::MARCA)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_escribe_lo_que_se_toca_y_respeta_los_limites() {
        let mut e = Estilo::default();
        assert!(!e.lua().contains("hl."));
        e.poner("esquinas", 900).unwrap();
        e.poner("inactivas", 85).unwrap();
        e.poner("desenfoque", 0).unwrap();
        e.poner("sombras", 0).unwrap();
        assert!(e.poner("otra", 1).is_err());
        let l = e.lua();
        assert!(l.contains("rounding = 40") && l.contains("inactive_opacity = 0.85"));
        assert!(l.contains("blur = { enabled = false, size = 1 }"));
        assert!(l.contains("shadow = { enabled = false }") && !l.contains("gaps_in"));
    }

    #[test]
    fn los_colores_se_van_al_quitar_la_opcion() {
        let mut e = Estilo {
            colores: Some(Colores {
                fondo: "#101010".into(),
                panel: "#202020".into(),
                acento: "#a0b0c0".into(),
                texto: "#ffffff".into(),
            }),
            ..Estilo::default()
        };
        assert!(e.lua().contains("rgb(a0b0c0)"));
        e.poner("colores_del_fondo", 0).unwrap();
        assert!(e.colores.is_none());
    }

    #[test]
    fn manda_el_tono_que_destaca_y_no_el_gris() {
        let img = image::RgbImage::from_fn(60, 60, |x, _| {
            if x < 45 {
                image::Rgb([120, 122, 121])
            } else {
                image::Rgb([220, 60, 140])
            }
        });
        let c = tono_vivo(&img).unwrap();
        assert!(c.0 > c.2 && c.2 > c.1, "{c:?}");
        let gris = image::RgbImage::from_pixel(9, 9, image::Rgb([90, 90, 90]));
        assert!(tono_vivo(&gris).is_none());
    }

    #[test]
    fn los_colores_del_tema_se_comprueban() {
        let v = |a: &str| serde_json::json!({"palette": {"background": "#101010", "surface": "#202020", "accent": a, "text": "#ffffff"}});
        assert_eq!(colores_de(&v("#e6b8c0")).unwrap().acento, "#e6b8c0");
        assert!(colores_de(&v("#x\") os.exit()")).is_none());
    }

    #[test]
    fn solo_cambia_la_linea_de_los_iconos() {
        assert_eq!(
            con_iconos(
                "[Settings]\ngtk-icon-theme-name=X\ngtk-theme-name=Y\n",
                "Tela"
            ),
            "[Settings]\ngtk-icon-theme-name=Tela\ngtk-theme-name=Y\n"
        );
        assert!(!iconos_instalados("../../etc") && !iconos_instalados("no-existe-este"));
    }

    #[test]
    fn la_linea_va_una_vez_y_al_final() {
        let uno = con_linea("a()\n", true);
        assert_eq!(con_linea(&uno, true), uno);
        assert_eq!(con_linea(&uno, false), "a()\n");
    }
}
