//! Traductor de `hyprland.conf` (hyprlang) a `hyprland.lua`.
//!
//! Las versiones recientes de Hyprland (comprobado con 0.57) solo leen Lua: un repositorio que
//! trae únicamente `hyprland.conf` arrancaría con la configuración de fábrica. Este módulo sigue
//! los `source`, resuelve variables y traduce opciones, atajos, reglas, animaciones, entorno y
//! autoarranque. Lo que no tiene equivalente conocido se anota en `sin_traducir`, no se inventa.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Definiciones de la API Lua que instala el propio Hyprland.
const RUTA_API: &str = "/usr/share/hypr/stubs/hl.meta.lua";

#[derive(Debug, Default, Clone)]
pub struct Traduccion {
    pub lua: String,
    pub traducidas: usize,
    pub sin_traducir: Vec<String>,
}

/// Convierte una ruta relativa a `~/.config` en la ruta real donde leerla.
pub type Resolutor<'a> = &'a dyn Fn(&Path) -> PathBuf;

/// ¿El Hyprland instalado entiende configuración Lua?
pub fn hyprland_usa_lua() -> bool {
    Path::new(RUTA_API).is_file()
}

/// Opciones que acepta la versión instalada; `None` si no se pueden consultar.
fn opciones_validas() -> Option<HashSet<String>> {
    let texto = std::fs::read_to_string(RUTA_API).ok()?;
    let claves: HashSet<String> = texto
        .lines()
        .skip_while(|l| !l.contains("@alias HL.ConfigKey"))
        .skip(1)
        .map_while(|l| l.strip_prefix("---| \"")?.strip_suffix('"'))
        .map(str::to_string)
        .collect();
    (!claves.is_empty()).then_some(claves)
}

/// Si `dir_hypr` solo trae `hyprland.conf`, escribe a su lado el `hyprland.lua` equivalente.
pub fn completar_carpeta(
    dir_hypr: &Path,
    resolver: Resolutor,
) -> Result<Option<Traduccion>, String> {
    let conf = dir_hypr.join("hyprland.conf");
    let lua = dir_hypr.join("hyprland.lua");
    if !es_archivo(&conf) || std::fs::symlink_metadata(&lua).is_ok() {
        return Ok(None);
    }
    let t = traducir_archivo(&conf, resolver)?;
    std::fs::write(&lua, &t.lua).map_err(|e| format!("no se pudo escribir hyprland.lua: {e}"))?;
    Ok(Some(t))
}

pub fn traducir_archivo(conf: &Path, resolver: Resolutor) -> Result<Traduccion, String> {
    let texto =
        std::fs::read_to_string(conf).map_err(|e| format!("no se pudo leer {conf:?}: {e}"))?;
    let mut t = Traductor::nuevo(resolver, opciones_validas());
    let dir = conf.parent().unwrap_or(Path::new("."));
    t.procesar(&texto, dir, 0);
    Ok(t.terminar())
}

fn es_archivo(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// Literal de cadena Lua con los caracteres especiales escapados.
pub fn cadena(s: &str) -> String {
    let mut r = String::with_capacity(s.len() + 2);
    r.push('"');
    for c in s.chars() {
        match c {
            '"' => r.push_str("\\\""),
            '\\' => r.push_str("\\\\"),
            '\n' => r.push_str("\\n"),
            '\r' => r.push_str("\\r"),
            '\0' => {}
            _ => r.push(c),
        }
    }
    r.push('"');
    r
}

/// Quita el comentario de una línea (`##` es una almohadilla literal).
fn sin_comentario(linea: &str) -> String {
    if linea.trim_start().starts_with('#') {
        return String::new();
    }
    let mut r = String::new();
    let mut it = linea.chars().peekable();
    while let Some(c) = it.next() {
        if c == '#' {
            if it.peek() == Some(&'#') {
                it.next();
                r.push('#');
                continue;
            }
            break;
        }
        r.push(c);
    }
    r.trim().to_string()
}

fn booleano(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn numero(v: &str) -> Option<f64> {
    let valido = v
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
    if !valido {
        return None;
    }
    v.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn es_color(v: &str) -> bool {
    v.starts_with("rgba(") || v.starts_with("rgb(") || v.starts_with("0x")
}

/// Trocea por espacios sin romper `rgba(1, 2, 3, 0.5)`.
fn trozos(v: &str) -> Vec<String> {
    let mut r = Vec::new();
    let mut actual = String::new();
    let mut nivel = 0i32;
    for c in v.chars() {
        match c {
            '(' => nivel += 1,
            ')' => nivel -= 1,
            _ => {}
        }
        if c.is_whitespace() && nivel <= 0 {
            if !actual.is_empty() {
                r.push(std::mem::take(&mut actual));
            }
        } else if !c.is_whitespace() {
            actual.push(c);
        }
    }
    if !actual.is_empty() {
        r.push(actual);
    }
    r
}

/// Valor Lua de un color o degradado (`rgba(..) rgba(..) 45deg`).
fn valor_color(v: &str) -> String {
    let partes = trozos(v);
    let colores: Vec<String> = partes
        .iter()
        .filter(|p| !p.ends_with("deg"))
        .map(|p| cadena(p))
        .collect();
    let angulo = partes
        .iter()
        .find_map(|p| p.strip_suffix("deg").and_then(numero));
    match (colores.len(), angulo) {
        (1, None) => colores[0].clone(),
        (_, a) => format!(
            "{{ colors = {{ {} }}, angle = {} }}",
            colores.join(", "),
            a.unwrap_or(0.0)
        ),
    }
}

/// Márgenes estilo CSS: `5`, `5 10`, `5,10,5,10`.
fn valor_margen(v: &str) -> Option<String> {
    let n: Vec<i64> = v
        .split([',', ' '])
        .filter(|s| !s.is_empty())
        .map(|s| numero(s).map(|f| f.round() as i64))
        .collect::<Option<_>>()?;
    let (a, d, b, i) = match n.as_slice() {
        [x] => return Some(x.to_string()),
        [x, y] => (x, y, x, y),
        [x, y, z] => (x, y, z, y),
        [x, y, z, w] => (x, y, z, w),
        _ => return None,
    };
    Some(format!(
        "{{ top = {a}, right = {d}, bottom = {b}, left = {i} }}"
    ))
}

fn valor(v: &str) -> String {
    if let Some(b) = booleano(v) {
        b.to_string()
    } else if numero(v).is_some() {
        v.trim_start_matches('+').to_string()
    } else {
        cadena(v)
    }
}

fn direccion(v: &str) -> Option<&'static str> {
    match v.trim() {
        "l" | "left" => Some("left"),
        "r" | "right" => Some("right"),
        "u" | "t" | "up" | "top" => Some("up"),
        "d" | "b" | "down" | "bottom" => Some("down"),
        _ => None,
    }
}

/// Nombres antiguos de opciones que cambiaron de sitio.
fn clave_actual(ruta: &str) -> String {
    match ruta {
        "decoration.drop_shadow" => "decoration.shadow.enabled",
        "decoration.shadow_range" => "decoration.shadow.range",
        "decoration.shadow_render_power" => "decoration.shadow.render_power",
        "decoration.shadow_offset" => "decoration.shadow.offset",
        "decoration.shadow_scale" => "decoration.shadow.scale",
        "decoration.col.shadow" => "decoration.shadow.color",
        "decoration.col.shadow_inactive" => "decoration.shadow.color_inactive",
        "misc.vfr" => "debug.vfr",
        otra => return otra.to_string(),
    }
    .to_string()
}

fn anidar(ruta: &str, valor: &str) -> String {
    let partes: Vec<&str> = ruta.split('.').collect();
    let mut r = String::new();
    for p in &partes {
        r.push_str(&format!("{{ {p} = "));
    }
    r.push_str(valor);
    r.push_str(&" }".repeat(partes.len()));
    r
}

fn identificador(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(|c: char| c.is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// `SUPER SHIFT` + `Q` → `SUPER + SHIFT + Q`.
fn combinacion(mods: &str, tecla: &str) -> String {
    let mut partes: Vec<String> = mods
        .split([' ', '_', '+', '&', '|'])
        .filter(|s| !s.is_empty())
        .map(|m| match m.to_ascii_uppercase().as_str() {
            "CONTROL" => "CTRL".to_string(),
            "MOD4" | "WIN" | "LOGO" => "SUPER".to_string(),
            "MOD1" => "ALT".to_string(),
            otro => otro.to_string(),
        })
        .collect();
    partes.push(tecla.trim().to_string());
    partes.join(" + ")
}

/// Selector de espacio: número si lo es, cadena si no.
fn espacio(v: &str) -> String {
    let v = v.trim();
    if v.parse::<u32>().is_ok() {
        v.to_string()
    } else {
        cadena(v)
    }
}

/// Dispatcher de hyprlang → expresión `hl.dsp.*`.
fn despachador(nombre: &str, arg: &str) -> Option<String> {
    let a = arg.trim();
    let xy = |relativo: bool| -> Option<String> {
        let resto = a.strip_prefix("exact").map(str::trim);
        let v: Vec<f64> = resto
            .unwrap_or(a)
            .split_whitespace()
            .map(numero)
            .collect::<Option<_>>()?;
        let [x, y] = v.as_slice() else {
            return None;
        };
        let rel = relativo && resto.is_none();
        Some(format!("{{ x = {x}, y = {y}, relative = {rel} }}"))
    };
    Some(match nombre.trim().to_ascii_lowercase().as_str() {
        "exec" => format!("hl.dsp.exec_cmd({})", cadena(a)),
        "execr" => format!("hl.dsp.exec_raw({})", cadena(a)),
        "killactive" | "closewindow" => "hl.dsp.window.close()".into(),
        "forcekillactive" => "hl.dsp.window.kill()".into(),
        "togglefloating" => "hl.dsp.window.float({ action = \"toggle\" })".into(),
        "setfloating" => "hl.dsp.window.float({ action = \"enable\" })".into(),
        "settiled" => "hl.dsp.window.float({ action = \"disable\" })".into(),
        "fullscreen" => format!(
            "hl.dsp.window.fullscreen({{ mode = \"{}\" }})",
            if a == "1" { "maximized" } else { "fullscreen" }
        ),
        "exit" => "hl.dsp.exit()".into(),
        "pseudo" => "hl.dsp.window.pseudo()".into(),
        "pin" => "hl.dsp.window.pin()".into(),
        "centerwindow" => "hl.dsp.window.center()".into(),
        "bringactivetotop" => "hl.dsp.window.bring_to_top()".into(),
        "togglesplit" | "swapsplit" => format!("hl.dsp.layout(\"{}\")", nombre.trim()),
        "layoutmsg" => format!("hl.dsp.layout({})", cadena(a)),
        "movefocus" => format!("hl.dsp.focus({{ direction = \"{}\" }})", direccion(a)?),
        "focusmonitor" => format!("hl.dsp.focus({{ monitor = {} }})", cadena(a)),
        "workspace" => format!("hl.dsp.focus({{ workspace = {} }})", espacio(a)),
        "movewindow" | "movewindoworgroup" => match a.strip_prefix("mon:") {
            Some(m) => format!("hl.dsp.window.move({{ monitor = {} }})", cadena(m)),
            None => format!(
                "hl.dsp.window.move({{ direction = \"{}\" }})",
                direccion(a)?
            ),
        },
        "swapwindow" => format!(
            "hl.dsp.window.swap({{ direction = \"{}\" }})",
            direccion(a)?
        ),
        "movetoworkspace" => format!("hl.dsp.window.move({{ workspace = {} }})", espacio(a)),
        "movetoworkspacesilent" => format!(
            "hl.dsp.window.move({{ workspace = {}, follow = false }})",
            espacio(a)
        ),
        "togglespecialworkspace" if a.is_empty() => "hl.dsp.workspace.toggle_special()".into(),
        "togglespecialworkspace" => format!("hl.dsp.workspace.toggle_special({})", cadena(a)),
        "movecurrentworkspacetomonitor" => {
            format!("hl.dsp.workspace.move({{ monitor = {} }})", cadena(a))
        }
        "resizeactive" => format!("hl.dsp.window.resize({})", xy(true)?),
        "moveactive" => format!("hl.dsp.window.move({})", xy(true)?),
        "cyclenext" => format!(
            "hl.dsp.window.cycle_next({{ next = {} }})",
            !a.contains("prev")
        ),
        "togglegroup" => "hl.dsp.group.toggle()".into(),
        "changegroupactive" if a == "b" => "hl.dsp.group.prev()".into(),
        "changegroupactive" => "hl.dsp.group.next()".into(),
        "submap" => format!("hl.dsp.submap({})", cadena(a)),
        "global" => format!("hl.dsp.global({})", cadena(a)),
        "dpms" => format!(
            "hl.dsp.dpms({{ action = \"{}\" }})",
            match a.split_whitespace().next()? {
                "on" => "enable",
                "off" => "disable",
                _ => "toggle",
            }
        ),
        _ => return None,
    })
}

/// Nombre actual de un efecto de regla de ventana o capa.
fn efecto_actual(n: &str) -> String {
    match n.to_ascii_lowercase().as_str() {
        "noblur" => "no_blur",
        "nofocus" => "no_focus",
        "noshadow" => "no_shadow",
        "noanim" => "no_anim",
        "nodim" => "no_dim",
        "noscreenshare" => "no_screen_share",
        "noinitialfocus" => "no_initial_focus",
        "nomaxsize" => "no_max_size",
        "stayfocused" => "stay_focused",
        "keepaspectratio" => "keep_aspect_ratio",
        "dimaround" => "dim_around",
        "idleinhibit" => "idle_inhibit",
        "suppressevent" => "suppress_event",
        "bordersize" => "border_size",
        "bordercolor" => "border_color",
        "maxsize" => "max_size",
        "minsize" => "min_size",
        "renderunfocused" => "render_unfocused",
        "focusonactivate" => "focus_on_activate",
        "ignorealpha" => "ignore_alpha",
        "blurpopups" => "blur_popups",
        "abovelock" => "above_lock",
        otro => return otro.to_string(),
    }
    .to_string()
}

fn condicion_actual(n: &str) -> String {
    match n {
        "initialClass" => "initial_class",
        "initialTitle" => "initial_title",
        "floating" => "float",
        "pinned" => "pin",
        "onworkspace" => "workspace",
        otra => otra,
    }
    .to_string()
}

/// `60%` → `monitor_w*0.6` (las reglas nuevas usan expresiones, no porcentajes).
fn expresion_geometria(v: &str) -> String {
    let partes: Vec<String> = trozos(v)
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let eje = if i == 0 { "monitor_w" } else { "monitor_h" };
            if let Some(f) = p.strip_suffix('%').and_then(numero) {
                format!("{eje}*{}", f / 100.0)
            } else if let Some(f) = p.strip_prefix("100%-").and_then(numero) {
                format!("{eje}-{f}")
            } else {
                p.clone()
            }
        })
        .collect();
    partes.join(" ")
}

/// Efecto con su valor Lua. Devuelve `None` si no hay equivalente.
fn efecto(texto: &str) -> Option<(String, String)> {
    let (n, v) = match texto.trim().split_once(char::is_whitespace) {
        Some((n, v)) => (n, v.trim()),
        None => (texto.trim(), ""),
    };
    match n {
        "ignorezero" => return Some(("ignore_alpha".into(), "0".into())),
        "noborder" => return Some(("border_size".into(), "0".into())),
        "norounding" => return Some(("rounding".into(), "0".into())),
        "unset" | "" => return None,
        _ => {}
    }
    let nombre = efecto_actual(n);
    if !identificador(&nombre) {
        return None;
    }
    let val = match nombre.as_str() {
        _ if v.is_empty() => "true".into(),
        "size" | "move" | "max_size" | "min_size" => cadena(&expresion_geometria(v)),
        "opacity" | "workspace" | "monitor" => cadena(v),
        "border_color" => valor_color(v),
        _ => match v {
            "1" if nombre.starts_with("no_") => "true".into(),
            "0" if nombre.starts_with("no_") => "false".into(),
            _ => valor(v),
        },
    };
    Some((nombre, val))
}

fn tabla(pares: &[(String, String)]) -> String {
    let t: Vec<String> = pares.iter().map(|(k, v)| format!("{k} = {v}")).collect();
    format!("{{ {} }}", t.join(", "))
}

/// Separa por comas respetando paréntesis (`rgba(1,2,3)` o `^(a|b,c)$`).
fn por_comas(v: &str) -> Vec<String> {
    let mut r = vec![String::new()];
    let mut nivel = 0i32;
    for c in v.chars() {
        match c {
            '(' | '[' => nivel += 1,
            ')' | ']' => nivel -= 1,
            _ => {}
        }
        if c == ',' && nivel <= 0 {
            r.push(String::new());
        } else if let Some(u) = r.last_mut() {
            u.push(c);
        }
    }
    r.iter().map(|s| s.trim().to_string()).collect()
}

struct Traductor<'a> {
    resolver: Resolutor<'a>,
    validas: Option<HashSet<String>>,
    vars: BTreeMap<String, String>,
    cuerpo: Vec<String>,
    /// Atajos pertenecientes al submapa abierto.
    submapa: Option<(String, Vec<String>)>,
    al_iniciar: Vec<String>,
    al_salir: Vec<String>,
    pila: Vec<String>,
    /// Pares del bloque especial abierto (`device`, `windowrule`, `layerrule`…).
    bloque: Vec<(String, String)>,
    curvas: HashSet<String>,
    sin_traducir: Vec<String>,
    traducidas: usize,
}

const BLOQUES: &[&str] = &["device", "windowrule", "layerrule", "monitorv2"];

impl<'a> Traductor<'a> {
    fn nuevo(resolver: Resolutor<'a>, validas: Option<HashSet<String>>) -> Self {
        Self {
            resolver,
            validas,
            vars: BTreeMap::new(),
            cuerpo: Vec::new(),
            submapa: None,
            al_iniciar: Vec::new(),
            al_salir: Vec::new(),
            pila: Vec::new(),
            bloque: Vec::new(),
            curvas: HashSet::from(["default".to_string(), "linear".to_string()]),
            sin_traducir: Vec::new(),
            traducidas: 0,
        }
    }

    fn emitir(&mut self, linea: String) {
        self.traducidas += 1;
        match &mut self.submapa {
            Some((_, l)) if linea.starts_with("hl.bind") => l.push(linea),
            _ => self.cuerpo.push(linea),
        }
    }

    fn omitir(&mut self, que: impl Into<String>) {
        self.sin_traducir.push(que.into());
    }

    fn expandir(&self, v: &str) -> String {
        if !v.contains('$') {
            return v.to_string();
        }
        let mut nombres: Vec<&String> = self.vars.keys().collect();
        nombres.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let mut r = v.to_string();
        for n in nombres {
            r = r.replace(&format!("${n}"), &self.vars[n]);
        }
        r
    }

    fn procesar(&mut self, texto: &str, dir: &Path, nivel: usize) {
        for cruda in texto.lines() {
            let linea = sin_comentario(cruda);
            if linea.is_empty() {
                continue;
            }
            if let Some(n) = linea.strip_suffix('{') {
                if self.pila.is_empty() {
                    self.bloque.clear();
                }
                self.pila.push(n.trim().replace('-', "_"));
                continue;
            }
            if linea == "}" {
                self.cerrar_bloque();
                continue;
            }
            // `clave { a = 1 }` en una sola línea no existe en hyprlang.
            let Some((k, v)) = linea.split_once('=') else {
                self.omitir(linea);
                continue;
            };
            let (k, v) = (k.trim().to_string(), v.trim().to_string());
            if let Some(n) = k.strip_prefix('$') {
                let v = self.expandir(&v);
                self.vars.insert(n.to_string(), v);
                continue;
            }
            let v = self.expandir(&v);
            if k == "source" {
                self.incluir(&v, dir, nivel);
                continue;
            }
            self.linea(&k, &v);
        }
    }

    fn incluir(&mut self, ruta: &str, dir: &Path, nivel: usize) {
        if nivel >= 12 {
            self.omitir(format!("source anidado en exceso: {ruta}"));
            return;
        }
        let patron = self.ruta_real(ruta, dir);
        let archivos = expandir_patron(&patron);
        if archivos.is_empty() {
            self.omitir(format!("source no encontrado: {ruta}"));
        }
        for a in archivos {
            match std::fs::read_to_string(&a) {
                Ok(t) => {
                    let d = a.parent().unwrap_or(dir).to_path_buf();
                    self.procesar(&t, &d, nivel + 1);
                }
                Err(e) => self.omitir(format!("source ilegible: {ruta} ({e})")),
            }
        }
    }

    fn ruta_real(&self, ruta: &str, dir: &Path) -> PathBuf {
        let r = ruta.trim_matches('"');
        let r = r.strip_prefix("./").unwrap_or(r);
        for pre in [
            "~/.config/",
            "$HOME/.config/",
            "$XDG_CONFIG_HOME/",
            "${XDG_CONFIG_HOME}/",
            "$HYPRLAND_CONFIG/../",
        ] {
            if let Some(resto) = r.strip_prefix(pre) {
                return (self.resolver)(Path::new(resto));
            }
        }
        // Rutas del autor (`/home/autor/.config/hypr/x.conf`).
        if r.starts_with("/home/") {
            if let Some((_, resto)) = r.split_once("/.config/") {
                return (self.resolver)(Path::new(resto));
            }
        }
        if Path::new(r).is_absolute() {
            PathBuf::from(r)
        } else {
            dir.join(r)
        }
    }

    fn cerrar_bloque(&mut self) {
        let Some(nombre) = self.pila.pop() else {
            return;
        };
        if !self.pila.is_empty() || !BLOQUES.contains(&nombre.as_str()) {
            return;
        }
        let pares = std::mem::take(&mut self.bloque);
        match nombre.as_str() {
            "device" => {
                let t: Vec<(String, String)> = pares
                    .into_iter()
                    .filter(|(_, v)| !v.is_empty())
                    .map(|(k, v)| {
                        let k = k.replace('-', "_");
                        let val = if k == "name" { cadena(&v) } else { valor(&v) };
                        (k, val)
                    })
                    .filter(|(k, _)| identificador(k))
                    .collect();
                if t.iter().any(|(k, _)| k == "name") {
                    self.emitir(format!("hl.device({})", tabla(&t)));
                }
            }
            "monitorv2" => {
                let t: Vec<(String, String)> = pares
                    .into_iter()
                    .filter(|(k, v)| identificador(k) && !v.is_empty())
                    .map(|(k, v)| (k, valor(&v)))
                    .collect();
                if t.iter().any(|(k, _)| k == "output") {
                    self.emitir(format!("hl.monitor({})", tabla(&t)));
                }
            }
            _ => {
                let mut cond = Vec::new();
                let mut efectos = Vec::new();
                for (k, v) in pares {
                    if let Some(c) = k.strip_prefix("match:") {
                        cond.push((condicion_actual(c), valor(&v)));
                    } else if k != "name" && k != "enable" {
                        efectos.extend(efecto(&format!("{k} {v}")));
                    }
                }
                self.regla(nombre == "windowrule", cond, efectos);
            }
        }
    }

    fn regla(&mut self, ventana: bool, cond: Vec<(String, String)>, efe: Vec<(String, String)>) {
        if cond.is_empty() || efe.is_empty() {
            return;
        }
        let f = if ventana { "window_rule" } else { "layer_rule" };
        let m = tabla(&cond);
        for (k, v) in efe {
            self.emitir(format!("hl.{f}({{ match = {m}, {k} = {v} }})"));
        }
    }

    fn linea(&mut self, k: &str, v: &str) {
        if self
            .pila
            .first()
            .is_some_and(|p| BLOQUES.contains(&p.as_str()))
        {
            self.bloque.push((k.to_string(), v.to_string()));
            return;
        }
        if self.pila.first().is_some_and(|p| p == "plugin") || k.starts_with("plugin:") {
            self.omitir(format!("plugin: {k} = {v}"));
            return;
        }
        match k {
            "exec-once" | "exec_once" | "execr-once" | "exec" | "execr" => {
                self.traducidas += 1;
                let mut orden = v.to_string();
                if let Some(r) = orden.strip_prefix('[') {
                    // `[workspace 1 silent] app`: la regla inicial no se conserva.
                    if let Some((_, app)) = r.split_once(']') {
                        orden = app.trim().to_string();
                    }
                }
                self.al_iniciar.push(orden);
            }
            "exec-shutdown" => {
                self.traducidas += 1;
                self.al_salir.push(v.to_string());
            }
            "env" | "envd" => match v.split_once(',') {
                Some((n, val)) => self.emitir(format!(
                    "hl.env({}, {})",
                    cadena(n.trim()),
                    cadena(val.trim())
                )),
                None => self.omitir(format!("env = {v}")),
            },
            "monitor" => self.monitor(v),
            "workspace" => self.espacio_regla(v),
            "bezier" => self.curva(v),
            "animation" => self.animacion(v),
            "gesture" => {
                let p = por_comas(v);
                match p.as_slice() {
                    [d, dir, acc, ..] if d.parse::<u8>().is_ok() => self.emitir(format!(
                        "hl.gesture({{ fingers = {d}, direction = {}, action = {} }})",
                        cadena(dir),
                        cadena(acc)
                    )),
                    _ => self.omitir(format!("gesture = {v}")),
                }
            }
            "submap" => {
                if let Some((n, lineas)) = self.submapa.take() {
                    self.cuerpo.push(format!(
                        "hl.define_submap({}, function()\n  {}\nend)",
                        cadena(&n),
                        lineas.join("\n  ")
                    ));
                }
                if v != "reset" {
                    self.submapa = Some((v.to_string(), Vec::new()));
                }
            }
            "unbind" => {
                let p = por_comas(v);
                if let [m, t, ..] = p.as_slice() {
                    self.emitir(format!("hl.unbind({})", cadena(&combinacion(m, t))));
                }
            }
            "windowrule" | "windowrulev2" | "layerrule" => self.regla_linea(k != "layerrule", v),
            "blurls" => self.regla(
                false,
                vec![("namespace".into(), cadena(v))],
                vec![("blur".into(), "true".into())],
            ),
            _ if k.starts_with("bind") && k[4..].bytes().all(|b| b.is_ascii_lowercase()) => {
                self.atajo(&k[4..], v)
            }
            _ => self.opcion(k, v),
        }
    }

    fn opcion(&mut self, k: &str, v: &str) {
        let mut ruta = self.pila.join(".");
        if !ruta.is_empty() {
            ruta.push('.');
        }
        ruta.push_str(k);
        let ruta = clave_actual(&ruta.replace(':', ".").replace('-', "_"));
        if ruta == "gestures.workspace_swipe" {
            if booleano(v) == Some(true) || v == "1" {
                self.emitir(
                    "hl.gesture({ fingers = 3, direction = \"horizontal\", action = \"workspace\" })"
                        .into(),
                );
            }
            return;
        }
        if v.is_empty() {
            return; // `kb_variant =` equivale al valor por defecto.
        }
        if !ruta.split('.').all(identificador)
            || self.validas.as_ref().is_some_and(|c| !c.contains(&ruta))
        {
            self.omitir(format!("{ruta} = {v}"));
            return;
        }
        let texto = ruta.starts_with("input.kb_")
            || ruta.contains("font_family")
            || ruta.ends_with("_regex")
            || ruta.ends_with(".layout");
        let val = if texto {
            cadena(v)
        } else if ruta.contains("gaps") && v.contains([',', ' ']) {
            match valor_margen(v) {
                Some(m) => m,
                None => {
                    self.omitir(format!("{ruta} = {v}"));
                    return;
                }
            }
        } else if es_color(v) {
            valor_color(v)
        } else {
            valor(v)
        };
        self.emitir(format!("hl.config({})", anidar(&ruta, &val)));
    }

    fn monitor(&mut self, v: &str) {
        let p = por_comas(v);
        let Some(salida) = p.first() else {
            return;
        };
        let mut t = vec![("output".to_string(), cadena(salida))];
        if p.get(1).is_some_and(|m| m == "disable") {
            t.push(("disabled".into(), "true".into()));
        } else {
            for (nombre, valor_) in ["mode", "position", "scale"].iter().zip(p.iter().skip(1)) {
                if !valor_.is_empty() {
                    let l = if *nombre == "scale" {
                        valor(valor_)
                    } else {
                        cadena(valor_)
                    };
                    t.push((nombre.to_string(), l));
                }
            }
            for par in p.get(4..).unwrap_or_default().chunks(2) {
                if let [k, val] = par {
                    if identificador(k) {
                        t.push((k.clone(), valor(val)));
                    }
                }
            }
        }
        self.emitir(format!("hl.monitor({})", tabla(&t)));
    }

    fn espacio_regla(&mut self, v: &str) {
        let p = por_comas(v);
        let Some((id, resto)) = p.split_first() else {
            return;
        };
        let mut t = vec![("workspace".to_string(), cadena(id))];
        for r in resto {
            let Some((k, val)) = r.split_once(':') else {
                continue;
            };
            let par = match k.trim() {
                "gapsin" => valor_margen(val).map(|m| ("gaps_in", m)),
                "gapsout" => valor_margen(val).map(|m| ("gaps_out", m)),
                "bordersize" => Some(("border_size", valor(val))),
                "border" => booleano(val).map(|b| ("no_border", (!b).to_string())),
                "rounding" => booleano(val).map(|b| ("no_rounding", (!b).to_string())),
                "shadow" => booleano(val).map(|b| ("no_shadow", (!b).to_string())),
                "monitor" => Some(("monitor", cadena(val))),
                "default" => Some(("default", valor(val))),
                "persistent" => Some(("persistent", valor(val))),
                "on-created-empty" => Some(("on_created_empty", cadena(val))),
                "defaultName" => Some(("default_name", cadena(val))),
                "layout" => Some(("layout", cadena(val))),
                _ => None,
            };
            t.extend(par.map(|(a, b)| (a.to_string(), b)));
        }
        if t.len() > 1 {
            self.emitir(format!("hl.workspace_rule({})", tabla(&t)));
        }
    }

    fn curva(&mut self, v: &str) {
        let p = por_comas(v);
        let n: Option<Vec<f64>> = p
            .get(1..5)
            .and_then(|s| s.iter().map(|x| numero(x)).collect());
        match (p.first(), n) {
            (Some(nombre), Some(n)) => {
                self.curvas.insert(nombre.clone());
                self.emitir(format!(
                    "hl.curve({}, {{ type = \"bezier\", points = {{ {{ {}, {} }}, {{ {}, {} }} }} }})",
                    cadena(nombre),
                    n[0],
                    n[1],
                    n[2],
                    n[3]
                ));
            }
            _ => self.omitir(format!("bezier = {v}")),
        }
    }

    fn animacion(&mut self, v: &str) {
        let p = por_comas(v);
        let [hoja, activa, resto @ ..] = p.as_slice() else {
            self.omitir(format!("animation = {v}"));
            return;
        };
        let activa = activa == "1" || booleano(activa) == Some(true);
        let mut t = vec![
            ("leaf".to_string(), cadena(hoja)),
            ("enabled".to_string(), activa.to_string()),
        ];
        if let Some(vel) = resto.first().filter(|s| numero(s).is_some()) {
            t.push(("speed".into(), vel.clone()));
            let curva = resto
                .get(1)
                .filter(|c| self.curvas.contains(*c))
                .map_or("default", String::as_str);
            t.push(("bezier".into(), cadena(curva)));
        }
        // Las capas no admiten los estilos propios de ventanas (p. ej. `gnomed`).
        let admite = |e: &str| {
            !hoja.starts_with("layers")
                || ["slide", "popin", "fade"].iter().any(|x| e.starts_with(x))
        };
        if let Some(estilo) = resto.get(2).filter(|s| !s.is_empty() && admite(s)) {
            t.push(("style".into(), cadena(estilo)));
        }
        self.emitir(format!("hl.animation({})", tabla(&t)));
    }

    fn atajo(&mut self, marcas: &str, v: &str) {
        let con_desc = marcas.contains('d');
        let raton = marcas.contains('m');
        let n = if con_desc { 5 } else { 4 };
        let p: Vec<&str> = v.splitn(n, ',').map(str::trim).collect();
        let (Some(mods), Some(tecla)) = (p.first(), p.get(1)) else {
            self.omitir(format!("bind = {v}"));
            return;
        };
        let i = if con_desc { 3 } else { 2 };
        let accion = p.get(i).copied().unwrap_or("");
        let arg = p.get(i + 1).copied().unwrap_or("");
        let dsp = if raton {
            match accion {
                "movewindow" => Some("hl.dsp.window.drag()".to_string()),
                "resizewindow" => Some("hl.dsp.window.resize()".to_string()),
                _ => None,
            }
        } else {
            despachador(accion, arg)
        };
        let Some(dsp) = dsp else {
            self.omitir(format!("bind{marcas} = {v}"));
            return;
        };
        if tecla.is_empty() || (*tecla == "catchall" && self.submapa.is_none()) {
            self.omitir(format!("bind{marcas} = {v}"));
            return;
        }
        let mut op: Vec<(String, String)> = Vec::new();
        for (c, nombre) in [
            ('m', "mouse"),
            ('e', "repeating"),
            ('l', "locked"),
            ('r', "release"),
            ('n', "non_consuming"),
            ('t', "transparent"),
            ('i', "ignore_mods"),
            ('p', "dont_inhibit"),
            ('o', "long_press"),
        ] {
            if marcas.contains(c) {
                op.push((nombre.into(), "true".into()));
            }
        }
        if con_desc {
            op.push(("description".into(), cadena(p.get(2).unwrap_or(&""))));
        }
        let keys = cadena(&combinacion(mods, tecla));
        let extra = if op.is_empty() {
            String::new()
        } else {
            format!(", {}", tabla(&op))
        };
        self.emitir(format!("hl.bind({keys}, {dsp}{extra})"));
    }

    /// Las tres sintaxis históricas: `float, ^(app)$`, `float, class:^(app)$` y
    /// `float on, match:class app`.
    fn regla_linea(&mut self, ventana: bool, v: &str) {
        let partes = por_comas(v);
        let mut cond = Vec::new();
        let mut efectos = Vec::new();
        for (i, p) in partes.iter().enumerate() {
            if let Some(m) = p.strip_prefix("match:") {
                if let Some((k, val)) = m.split_once(char::is_whitespace) {
                    cond.push((condicion_actual(k), valor(val.trim())));
                }
                continue;
            }
            let clave = p.split_once(':').filter(|(k, _)| {
                matches!(
                    *k,
                    "class"
                        | "title"
                        | "initialClass"
                        | "initialTitle"
                        | "xwayland"
                        | "floating"
                        | "fullscreen"
                        | "pinned"
                        | "focus"
                        | "workspace"
                        | "onworkspace"
                        | "tag"
                        | "namespace"
                )
            });
            match clave {
                Some((k, val)) if i > 0 => {
                    let logico = matches!(
                        k,
                        "xwayland" | "floating" | "fullscreen" | "pinned" | "focus"
                    );
                    let l = if logico {
                        (val == "1" || booleano(val) == Some(true)).to_string()
                    } else {
                        cadena(val)
                    };
                    cond.push((condicion_actual(k), l));
                }
                _ if i > 0 && cond.is_empty() && !v.contains("match:") => {
                    let k = if ventana { "class" } else { "namespace" };
                    cond.push((k.to_string(), cadena(p)));
                }
                _ => match efecto(p) {
                    Some(e) => efectos.push(e),
                    None => self.omitir(format!("regla: {v}")),
                },
            }
        }
        if cond.is_empty() || efectos.is_empty() {
            self.omitir(format!("regla: {v}"));
            return;
        }
        self.regla(ventana, cond, efectos);
    }

    fn terminar(mut self) -> Traduccion {
        if self.submapa.is_some() {
            self.linea("submap", "reset");
        }
        let mut lua = String::from(
            "-- Generado por Gea a partir de hyprland.conf: esta versión de Hyprland solo lee Lua.\n\n",
        );
        for l in &self.cuerpo {
            lua.push_str(l);
            lua.push('\n');
        }
        for (evento, ordenes) in [
            ("hyprland.start", &self.al_iniciar),
            ("hyprland.shutdown", &self.al_salir),
        ] {
            if !ordenes.is_empty() {
                lua.push_str(&format!("\nhl.on(\"{evento}\", function()\n"));
                for o in ordenes {
                    lua.push_str(&format!("  hl.exec_cmd({})\n", cadena(o)));
                }
                lua.push_str("end)\n");
            }
        }
        if !self.sin_traducir.is_empty() {
            lua.push_str("\n-- Sin equivalente conocido (no aplicado):\n");
            for s in &self.sin_traducir {
                lua.push_str(&format!("--   {}\n", s.replace(['\n', '\r'], " ")));
            }
        }
        Traduccion {
            lua,
            traducidas: self.traducidas,
            sin_traducir: self.sin_traducir,
        }
    }
}

/// Resuelve un único `*` en el nombre de archivo (`conf.d/*.conf`).
fn expandir_patron(p: &Path) -> Vec<PathBuf> {
    let nombre = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let Some((pre, suf)) = nombre.split_once('*') else {
        return if p.is_file() {
            vec![p.to_path_buf()]
        } else {
            Vec::new()
        };
    };
    let Some(rd) = p.parent().and_then(|d| std::fs::read_dir(d).ok()) else {
        return Vec::new();
    };
    let mut r: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|a| {
            a.is_file()
                && a.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    n.len() >= pre.len() + suf.len() && n.starts_with(pre) && n.ends_with(suf)
                })
        })
        .collect();
    r.sort();
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn traducir(t: &str) -> Traduccion {
        let r = |p: &Path| p.to_path_buf();
        let mut x = Traductor::nuevo(&r, None);
        x.procesar(t, Path::new("/nada"), 0);
        x.terminar()
    }

    #[test]
    fn traduce_opciones_atajos_y_arranque() {
        let t = traducir(
            "$mod = SUPER\n$modShift = SUPER SHIFT\ngeneral {\n gaps_out = 5,10\n col.active_border = rgba(11223344) rgba(55667788) 45deg\n}\nbind = $mod, Q, killactive, # cerrar\nbindm = $mod, mouse:272, movewindow\nbind = $modShift, 1, movetoworkspace, 1\nexec-once = waybar & \"x\"\n",
        );
        for esperado in [
            "hl.config({ general = { gaps_out = { top = 5, right = 10, bottom = 5, left = 10 } } })",
            "colors = { \"rgba(11223344)\", \"rgba(55667788)\" }, angle = 45",
            "hl.bind(\"SUPER + Q\", hl.dsp.window.close())",
            "hl.bind(\"SUPER + mouse:272\", hl.dsp.window.drag(), { mouse = true })",
            "hl.bind(\"SUPER + SHIFT + 1\", hl.dsp.window.move({ workspace = 1 }))",
            "hl.exec_cmd(\"waybar & \\\"x\\\"\")",
        ] {
            assert!(t.lua.contains(esperado), "falta {esperado} en:\n{}", t.lua);
        }
        assert!(t.sin_traducir.is_empty(), "{:?}", t.sin_traducir);
    }

    #[test]
    fn traduce_las_tres_sintaxis_de_reglas() {
        let t = traducir(
            "windowrule = float, ^(pavu)$\nwindowrulev2 = size 60% 50%, class:^(a)$, floating:1\nwindowrule = no_blur on, match:class x, match:float true\nwindowrule {\n name = z\n match:class = ^$\n no_focus = true\n}\nlayerrule = ignorezero, waybar\n",
        );
        for esperado in [
            "match = { class = \"^(pavu)$\" }, float = true",
            "match = { class = \"^(a)$\", float = true }, size = \"monitor_w*0.6 monitor_h*0.5\"",
            "match = { class = \"x\", float = true }, no_blur = true",
            "match = { class = \"^$\" }, no_focus = true",
            "hl.layer_rule({ match = { namespace = \"waybar\" }, ignore_alpha = 0 })",
        ] {
            assert!(t.lua.contains(esperado), "falta {esperado} en:\n{}", t.lua);
        }
    }

    #[test]
    fn lo_desconocido_se_anota_y_no_puede_inyectar_lua() {
        let t = traducir("bind = SUPER, X, inventado, 1\nexec-once = a\") os.execute(\"b\n");
        assert_eq!(t.sin_traducir.len(), 1);
        assert!(t.lua.contains("hl.exec_cmd(\"a\\\") os.execute(\\\"b\")"));
    }

    #[test]
    fn los_rotulos_de_almohadillas_son_comentarios() {
        let t = traducir("######\n### X ###\nexec-once = a ## b # c\n");
        assert!(t.sin_traducir.is_empty(), "{:?}", t.sin_traducir);
        assert!(t.lua.contains("hl.exec_cmd(\"a # b\")"));
    }

    #[test]
    fn submapa_y_animacion_con_curva_inexistente() {
        let t = traducir(
            "submap = r\nbinde = , right, resizeactive, 10 0\nbind = , escape, submap, reset\nsubmap = reset\nanimation = windows, 1, 5, falta, slide\n",
        );
        assert!(t.lua.contains("hl.define_submap(\"r\", function()"));
        assert!(t.lua.contains("relative = true }), { repeating = true })"));
        assert!(t.lua.contains("bezier = \"default\", style = \"slide\""));
    }
}
