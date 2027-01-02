//! Capa de Gea sobre un tema recién instalado (Hyprland con configuración Lua).
//!
//! Se carga al final del `hyprland.lua` del tema y aporta dos cosas:
//! - **Lo tuyo**: idioma, teclado, ratón y monitores de la sesión en marcha, y tu archivo de
//!   ajustes propio (`mis-ajustes.lua`, `user.lua`…), sin lo que dependía del shell anterior.
//! - **Lo que le falte al tema**: botones − □ ✕ y dock, con los colores del propio tema.
//!
//! Todo se escribe dentro de la carpeta `hypr` instalada, así que al revertir desaparece.

use crate::decoracion::{self, Accion, Paleta};
use crate::hyprlang::cadena;
use crate::idioma::dos;
use crate::instalar::{self, Plan};
use crate::{fondos_perfil, motor, preview, relevo, traductor};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const CAPA: &str = "gea-capa.lua";
const PERSONAL: &str = "gea-personal.lua";
const DOCK_GUION: &str = "gea-dock.sh";
const PANELES: &str = "gea-paneles.sh";
const LANZADOR: &str = "gea-lanzador.sh";
const ICONOS: &str = "gea-iconos.sh";
/// Primera línea del `hyprland.lua` instalado: recuerda qué arranca el tema al iniciar sesión,
/// para poder arrancarlo también en vivo, sin cerrarla.
const INICIO: &str = "gea_inicio = {}; do local on = hl.on; hl.on = function(e, f) if e == \"hyprland.start\" then gea_inicio[#gea_inicio + 1] = f end return on(e, f) end end -- gea-inicio\n";
const PROGRAMA_DOCK: &str = "nwg-dock-hyprland";
/// Nombres habituales del archivo donde cada uno guarda sus ajustes propios.
const NOMBRES_PERSONALES: &[&str] = &[
    "mis-ajustes.lua",
    "user.lua",
    "custom.lua",
    "personal.lua",
    "local.lua",
    "overrides.lua",
];

const INTERFAZ: &str = "interfaz-previa.json";
const ESQUEMA: &str = "org.gnome.desktop.interface";
/// Lo que los temas suelen cambiar con `gsettings` al arrancar: no está en ningún archivo suyo.
const CLAVES_INTERFAZ: &[&str] = &[
    "gtk-theme",
    "icon-theme",
    "cursor-theme",
    "cursor-size",
    "font-name",
    "document-font-name",
    "monospace-font-name",
    "color-scheme",
];

fn gsettings(args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("gsettings")
        .args(args)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn interfaz_actual() -> std::collections::BTreeMap<String, String> {
    CLAVES_INTERFAZ
        .iter()
        .filter_map(|c| Some((c.to_string(), gsettings(&["get", ESQUEMA, c])?)))
        .collect()
}

fn restaurar_interfaz(copia: &Path) {
    let previa = fs::read(copia.join(INTERFAZ))
        .ok()
        .and_then(|b| serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&b).ok())
        .unwrap_or_default();
    for (c, v) in previa {
        if CLAVES_INTERFAZ.contains(&c.as_str()) {
            let _ = gsettings(&["set", ESQUEMA, &c, &v]);
        }
    }
}

/// Ajustes de la sesión en marcha, como líneas Lua.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sesion {
    pub generales: Vec<String>,
    pub monitores: Vec<String>,
}

fn consultar(orden: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&preview::hyprland_enviar(orden).ok()?).ok()
}

/// Lee idioma, teclado, ratón y monitores tal como están ahora mismo.
pub fn capturar_sesion() -> Sesion {
    let mut s = Sesion::default();
    for v in ["LANG", "LANGUAGE", "LC_ALL"] {
        if let Ok(x) = std::env::var(v) {
            if !x.is_empty() {
                s.generales
                    .push(format!("hl.env({}, {})", cadena(v), cadena(&x)));
            }
        }
    }
    for o in [
        "kb_layout",
        "kb_variant",
        "kb_model",
        "kb_options",
        "follow_mouse",
        "sensitivity",
        "accel_profile",
        "numlock_by_default",
    ] {
        if let Some(l) =
            consultar(&format!("j/getoption input:{o}")).and_then(|j| linea_opcion(o, &j))
        {
            s.generales.push(l);
        }
    }
    if let Some(serde_json::Value::Array(m)) = consultar("j/monitors") {
        s.monitores = m.iter().filter_map(linea_monitor).collect();
    }
    s
}

fn linea_opcion(nombre: &str, j: &serde_json::Value) -> Option<String> {
    if j["set"] != true {
        return None;
    }
    let valor = if let Some(t) = j["str"].as_str() {
        // La distribución se fija siempre; el resto, solo si no está vacío.
        if t == "[[EMPTY]]" {
            return None;
        }
        cadena(t)
    } else if j["int"].is_i64() {
        j["int"].to_string()
    } else if j["float"].is_number() {
        j["float"].to_string()
    } else if j["bool"].is_boolean() {
        j["bool"].to_string()
    } else {
        return None;
    };
    Some(format!("hl.config({{ input = {{ {nombre} = {valor} }} }})"))
}

fn linea_monitor(m: &serde_json::Value) -> Option<String> {
    let n = |k: &str| m[k].as_f64();
    let nombre = m["name"].as_str()?;
    Some(format!(
        "hl.monitor({{ output = {}, mode = \"{}x{}@{:.3}\", position = \"{}x{}\", scale = {}, transform = {} }})",
        cadena(nombre),
        n("width")?,
        n("height")?,
        n("refreshRate")?,
        n("x")?,
        n("y")?,
        n("scale")?,
        n("transform")?
    ))
}

/// Archivo de ajustes propio del usuario dentro de una carpeta `hypr`.
pub fn archivo_personal(hypr: &Path) -> Option<PathBuf> {
    NOMBRES_PERSONALES
        .iter()
        .map(|n| hypr.join(n))
        .find(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
}

/// Dónde y cómo se escribe la capa.
pub struct Destino<'a> {
    /// Carpeta `hypr` instalada, con su `hyprland.lua`.
    pub hypr: &'a Path,
    /// La misma carpeta vista desde la sesión que la va a cargar.
    pub visible: &'a Path,
    /// Carpeta `hypr` del usuario antes de aplicar el tema.
    pub anterior: Option<&'a Path>,
    /// El proyecto, visto desde la sesión que carga la capa (por si trae su propio lanzador).
    pub repo_visible: &'a Path,
    /// Vista previa: no se fijan monitores y hyprbars se carga a mano.
    pub demo: bool,
}

/// Escribe la capa y la engancha al final de `hyprland.lua`. Devuelve avisos para el usuario.
pub fn escribir(
    repo: &Path,
    plan: &Plan,
    sesion: &Sesion,
    d: &Destino,
) -> Result<Vec<String>, String> {
    let principal = d.hypr.join("hyprland.lua");
    let Ok(actual) = fs::read_to_string(&principal) else {
        return Ok(Vec::new()); // Compositor sin configuración Lua: no hay dónde enganchar.
    };
    let ajustes = decoracion::cargar_ajustes(&decoracion::ruta_ajustes());
    let mut dec = decoracion::planificar(repo, &ajustes);
    if !dec.paleta_del_dotfiles {
        if let Some(p) = paleta_de_fondo(repo) {
            dec.paleta = p;
        }
    }
    let mut avisos = Vec::new();
    let mut lua = String::from("-- Capa de Gea sobre el tema. No la edites: se vuelve a crear.\n");

    let plugin = buscar_hyprbars();
    let botones = dec.botones == Accion::Crear && plugin.is_some();
    if dec.botones == Accion::Crear && plugin.is_none() {
        avisos.push(format!(
            "{} hyprpm add https://github.com/hyprwm/hyprland-plugins && hyprpm enable hyprbars",
            dos(
                "Este tema no trae botones − □ ✕. Para que Gea los añada, instala hyprbars:",
                "This theme has no − □ ✕ buttons. For Gea to add them, install hyprbars:"
            )
        ));
    }
    let dock = dec.dock == Accion::Crear && en_path(PROGRAMA_DOCK);
    if dec.dock == Accion::Crear && !dock {
        avisos.push(format!(
            "{} {PROGRAMA_DOCK}",
            dos(
                "Este tema no trae dock. Para que Gea lo añada, instala:",
                "This theme has no dock. For Gea to add one, install:"
            )
        ));
    }

    if ajustes.personales {
        for l in &sesion.generales {
            lua.push_str(l);
            lua.push('\n');
        }
        if !d.demo {
            for l in &sesion.monitores {
                lua.push_str(l);
                lua.push('\n');
            }
        }
        if let Some(p) = d.anterior.and_then(archivo_personal) {
            fs::copy(&p, d.hypr.join(PERSONAL)).map_err(|e| e.to_string())?;
            lua.push_str(&lua_personal(
                &d.visible.join(PERSONAL),
                &ordenes_ajenas(plan, dock, botones),
                botones,
                d.demo,
            ));
        }
    }
    // Después de los atajos del tema y de los propios, para mandar sobre ellos.
    if ajustes.captura && !d.demo && crate::captura::disponible() {
        if let Ok(exe) = std::env::current_exe() {
            lua.push_str(&lua_captura(&exe));
        }
    }
    if ajustes.panel && !d.demo && crate::estilo::panel_disponible() {
        if let Ok(exe) = std::env::current_exe() {
            lua.push_str(&crate::estilo::lua_atajos(&exe));
        }
    }
    if botones {
        if let Some(so) = &plugin {
            let carga = if d.demo {
                format!("hyprctl plugin load {}", so.display())
            } else {
                // Gea los carga y, si una actualización los dejó atrás, ofrece recompilarlos.
                match std::env::current_exe() {
                    Ok(gea) => format!("'{}' updates start", gea.display()),
                    Err(_) => "hyprpm reload".to_string(),
                }
            };
            lua.push_str(&al_iniciar(&cadena(&carga)));
        }
        lua.push_str(LUA_MINIMIZAR);
        lua.push_str(&decoracion::lua_botones(&dec.paleta));
    }
    let guion = |n: &str| cadena(&format!("sh '{}'", d.visible.join(n).display()));
    escribir_paneles(d.repo_visible, plan, d)?;
    lua.push_str(&al_iniciar(&guion(PANELES)));
    if dock {
        escribir_dock(d, &dec.paleta, ajustes.dock_esconder)?;
        lua.push_str(&LUA_ICONOS.replace(
            "@GUION@",
            &cadena(&format!("sh '{}' ", d.visible.join(ICONOS).display())),
        ));
        lua.push_str(&al_iniciar(&guion(DOCK_GUION)));
        // Una pantalla que se enciende más tarde también recibe su dock.
        lua.push_str(&format!(
            "hl.on(\"monitor.added\", function() hl.exec_cmd({}) end)\n",
            guion(DOCK_GUION)
        ));
    }
    if dock || !actual.contains("SUPER_L") {
        escribir_lanzador(d, &dec.paleta, lanzador_del_tema(&actual).as_deref())?;
    }
    if !actual.contains("SUPER_L") {
        // Tecla Windows sola: lo mismo que los nueve puntos del dock.
        lua.push_str(&format!(
            "hl.bind(\"SUPER + SUPER_L\", hl.dsp.exec_cmd({}), {{ release = true }})\n",
            guion(LANZADOR)
        ));
    }
    fs::write(d.hypr.join(CAPA), lua).map_err(|e| e.to_string())?;
    let sin_inicio = actual.strip_prefix(INICIO).unwrap_or(&actual);
    let nuevo = decoracion::poner_bloque(sin_inicio, &d.visible.join(CAPA))?;
    let nuevo = crate::escritorio::con_inicio(&nuevo, ajustes.iconos_escritorio && !d.demo);
    let nuevo = if d.demo || crate::mascotas::escribir().is_err() {
        nuevo
    } else {
        crate::mascotas::con_linea(&nuevo)
    };
    let nuevo = crate::estilo::con_linea(&nuevo, !d.demo && crate::estilo::sigue_al_tema());
    fs::write(&principal, format!("{INICIO}{nuevo}")).map_err(|e| e.to_string())?;
    Ok(avisos)
}

fn lua_captura(gea: &Path) -> String {
    [
        ("Print", "area"),
        ("SHIFT + Print", "screen"),
        ("SUPER + SHIFT + S", "area"),
    ]
    .iter()
    .map(|(tecla, modo)| {
        format!(
            "pcall(hl.unbind, \"{tecla}\")\nhl.bind(\"{tecla}\", hl.dsp.exec_cmd({}))\n",
            cadena(&format!("'{}' shot {modo}", gea.display()))
        )
    })
    .collect()
}

fn al_iniciar(orden: &str) -> String {
    format!("hl.on(\"hyprland.start\", function() hl.exec_cmd({orden}) end)\n")
}

/// Colores sacados del fondo del tema cuando sus archivos no los declaran.
fn paleta_de_fondo(repo: &Path) -> Option<Paleta> {
    let img = crate::vista_aislada::fondo_del_tema(repo)?;
    let p = crate::paleta::Paleta::desde_imagen(&img).ok()?;
    Paleta::desde_general(&p)
}

fn en_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

/// hyprbars compilado por hyprpm para este usuario.
fn buscar_hyprbars() -> Option<PathBuf> {
    let base = Path::new("/var/cache/hyprpm").join(std::env::var_os("USER")?);
    fs::read_dir(base)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join("hyprbars.so"))
        .find(|p| p.is_file())
}

/// Trozos de orden que delatan que un atajo era del shell que se sustituye.
fn ordenes_ajenas(plan: &Plan, dock: bool, botones: bool) -> Vec<String> {
    let mut v: Vec<String> = motor::MOTORES
        .iter()
        .filter(|m| !plan.motores.iter().any(|d| d.nombre == m.nombre))
        .flat_map(|m| m.programas)
        .filter(|p| p.len() > 4) // «qs», «ags» o «rofi» aparecerían dentro de otras palabras.
        .map(|p| p.to_string())
        .collect();
    if dock {
        v.push(PROGRAMA_DOCK.into());
    }
    if botones {
        // Ya los carga Gea: dos veces a la vez repetía los avisos.
        v.push("hyprpm reload".into());
    }
    v
}

/// Carga el archivo del usuario con un `hl` filtrado: fuera lo del shell anterior y, si Gea pone
/// los botones, también los que él tuviera con otros colores.
fn lua_personal(ruta: &Path, ajenas: &[String], botones: bool, demo: bool) -> String {
    let lista: Vec<String> = ajenas.iter().map(|a| cadena(a)).collect();
    LUA_PERSONAL
        .replace("@RUTA@", &cadena(&ruta.to_string_lossy()))
        .replace("@AJENAS@", &lista.join(", "))
        .replace("@BOTONES@", &botones.to_string())
        .replace("@DEMO@", &demo.to_string())
}

const LUA_PERSONAL: &str = r#"do
    local ajenas, botones, demo = { @AJENAS@ }, @BOTONES@, @DEMO@
    local function ajena(orden)
        for _, a in ipairs(ajenas) do
            if type(orden) == "string" and orden:find(a, 1, true) then return true end
        end
        return false
    end
    local function nada() end
    local mio = setmetatable({}, { __index = hl })
    mio.dsp = setmetatable({
        exec_cmd = function(orden, reglas)
            if ajena(orden) then return nil end
            return hl.dsp.exec_cmd(orden, reglas)
        end,
    }, { __index = hl.dsp })
    mio.exec_cmd = function(orden, reglas)
        if not ajena(orden) then hl.exec_cmd(orden, reglas) end
    end
    mio.bind = function(teclas, accion, opciones)
        if accion ~= nil then return hl.bind(teclas, accion, opciones) end
    end
    mio.on = function(evento, f)
        if evento == "window.minimize" then gea_minimizar_propio = true end
        return hl.on(evento, f)
    end
    mio.window_rule = function(regla)
        if not (hl.plugin and hl.plugin.hyprbars) then
            for k in pairs(regla) do
                if type(k) == "string" and k:find("^hyprbars:") then regla[k] = nil end
            end
        end
        return hl.window_rule(regla)
    end
    if botones then
        mio.plugin = { hyprbars = { add_button = nada } }
        mio.config = function(c)
            c.plugin = nil
            if next(c) ~= nil then hl.config(c) end
        end
    end
    if demo then mio.monitor = nada end
    local f = loadfile(@RUTA@, "t", setmetatable({ hl = mio }, { __index = _G, __newindex = _G }))
    if f then pcall(f) end
end
"#;

/// Minimizar de verdad: cada ventana a su espacio oculto; al elegirla en el dock, vuelve.
const LUA_MINIMIZAR: &str = r#"
local function gea_oculta(w)
    return w and w.workspace and tostring(w.workspace.name):match("^special:gea%-%x+$") ~= nil
end
local gea_moviendo = {}
function gea_minimizar(w)
    w = w or hl.get_active_window()
    if not w or not w.mapped or not w.workspace or w.workspace.special then return end
    local id = tostring(w.address):match("^0x(%x+)$")
    if not id then return end
    gea_moviendo[w.address] = true
    hl.dispatch(hl.dsp.window.move({ window = w, workspace = "special:gea-" .. id, follow = false }))
    gea_moviendo[w.address] = nil
end
local function gea_restaurar(w)
    if not gea_oculta(w) or gea_moviendo[w.address] then return end
    local destino = w.monitor and w.monitor.active_workspace
    if not destino or destino.special then return end
    gea_moviendo[w.address] = true
    hl.dispatch(hl.dsp.window.move({ window = w, workspace = destino.addressable_name, follow = false }))
    gea_moviendo[w.address] = nil
end
if not gea_minimizar_propio then
    hl.on("window.minimize", function(w, si)
        if si then gea_minimizar(w) else gea_restaurar(w) end
    end)
    hl.on("window.active", function(w)
        if gea_oculta(w) and w.workspace.visible then gea_restaurar(w) end
    end)
end
"#;

fn ejecutable(ruta: &Path, texto: &str) -> Result<(), String> {
    fs::write(ruta, texto).map_err(|e| e.to_string())?;
    fs::set_permissions(ruta, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

fn escribir_dock(d: &Destino, p: &Paleta, esconder: bool) -> Result<(), String> {
    for (n, t) in [
        ("gea-dock.css", decoracion::css_dock(p)),
        ("gea-dock.svg", decoracion::svg_lanzador(&p.acento)),
    ] {
        fs::write(d.hypr.join(n), t).map_err(|e| e.to_string())?;
    }
    ejecutable(&d.hypr.join(ICONOS), GUION_ICONOS)?;
    ejecutable(
        &d.hypr.join(DOCK_GUION),
        &GUION_DOCK
            .replace("@V@", &d.visible.to_string_lossy())
            // El borde sensible va en «top»: un juego a pantalla completa lo tapa.
            .replace("@ESCONDER@", if esconder { "-d -hl top" } else { "-x" }),
    )
}

/// Avisa de cada ventana nueva, para que tenga icono antes de que el dock la dibuje.
const LUA_ICONOS: &str = r#"hl.on("window.open_early", function(w)
    local c = w and tostring(w.class or "")
    if c and c:match("^[%w%._%- ]+$") then hl.exec_cmd(@GUION@ .. "'" .. c .. "'") end
end)
"#;

/// Crea una ficha oculta para las ventanas que no tienen: sin ella el dock pinta una X.
const GUION_ICONOS: &str = r#"#!/bin/sh
# Iconos para el dock. No lo edites: Gea lo vuelve a crear.
D="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
SITIOS="$D /usr/local/share/applications /usr/share/applications $HOME/.local/share/flatpak/exports/share/applications /var/lib/flatpak/exports/share/applications"
ficha() {
  c="$1"
  case "$c" in ""|.*|*[!A-Za-z0-9._\ -]*) return ;; esac
  for s in $SITIOS; do
    [ -n "$(find -L "$s" -maxdepth 1 -iname "$c.desktop" 2>/dev/null | head -n1)" ] && return
  done
  # Otra ficha puede reconocer la ventana con distinto nombre: se toma su icono.
  f=$(grep -ilsx -- "StartupWMClass=$c" $(for s in $SITIOS; do ls "$s"/*.desktop 2>/dev/null | grep -v ' '; done) | head -n1)
  i=""
  [ -n "$f" ] && i=$(sed -n 's/^Icon=//p' "$f" | head -n1)
  case "$c" in steam_app_*) i="steam_icon_${c#steam_app_}" ;; esac
  mkdir -p "$D"
  printf '[Desktop Entry]\nType=Application\nName=%s\nIcon=%s\nExec=true\nNoDisplay=true\nX-Gea-Icono=true\n' "$c" "${i:-application-x-executable}" > "$D/$c.desktop"
}
if [ $# -gt 0 ]; then ficha "$1"; exit; fi
PATH="/usr/local/bin:/usr/bin:$PATH"
{ hyprctl clients | sed -n 's/^[[:space:]]*class: //p'; cat "$HOME/.cache/nwg-dock-pinned" 2>/dev/null; } | sort -u | while read -r c; do ficha "$c"; done
"#;

/// Un dock por pantalla, con los colores del tema.
const GUION_DOCK: &str = r#"#!/bin/sh
# Dock de Gea. No lo edites: se vuelve a crear.
PATH="/usr/local/bin:/usr/bin:$PATH:$HOME/.local/bin"
# De uno en uno: al arrancar pueden llegar varios avisos de pantalla seguidos.
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/gea-dock.lock"
flock -w 15 9
sleep 1
sh '@V@/gea-iconos.sh' 9>&-
pkill -x -u "$(id -u)" nwg-dock-hyprla && sleep 0.6
for m in $(hyprctl monitors | awk '/^Monitor/ { print $2 }'); do
  setsid -f nwg-dock-hyprland -m -o "$m" -p bottom -a center -l top -i 40 -mb 10 @ESCONDER@ \
    -s ../hypr/gea-dock.css -ico '@V@/gea-dock.svg' -c 'sh @V@/gea-lanzador.sh' >/dev/null 2>&1 9>&-
done
"#;

/// Menú de aplicaciones integrado en el panel del tema (atajo `global` de su shell). Los que
/// son guiones externos no se usan: suelen depender de complementos que faltan.
fn lanzador_del_tema(lua: &str) -> Option<String> {
    lua.lines()
        .map(str::trim)
        .filter(|l| l.starts_with("hl.bind("))
        .filter_map(|l| literal_tras(l, "hl.dsp.global("))
        .find(|g| g.to_lowercase().contains("launcher"))
        .map(|g| format!("hyprctl dispatch 'hl.dsp.global({})'", cadena(&g)))
}

/// Primera cadena Lua entre comillas dobles que sigue a `marca`, ya sin escapes.
fn literal_tras(linea: &str, marca: &str) -> Option<String> {
    let resto = linea.split_once(marca)?.1.trim_start().strip_prefix('"')?;
    let mut r = String::new();
    let mut it = resto.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return Some(r),
            '\\' => r.push(it.next()?),
            _ => r.push(c),
        }
    }
    None
}

/// Menú de todas las aplicaciones: el del tema o, si no trae, una cuadrícula con sus colores.
fn escribir_lanzador(d: &Destino, p: &Paleta, propio: Option<&str>) -> Result<(), String> {
    fs::write(
        d.hypr.join("gea-lanzador.rasi"),
        RASI.replace("@FONDO@", &p.fondo)
            .replace("@BUSCAR@", dos("Buscar…", "Search…"))
            .replace("@PANEL@", &p.panel)
            .replace("@ACENTO@", &p.acento)
            .replace("@TEXTO@", &p.texto),
    )
    .map_err(|e| e.to_string())?;
    let cuerpo = match propio {
        Some(o) => o.to_string(),
        None => GUION_LANZADOR
            .replace("@V@", &d.visible.to_string_lossy())
            .replace(
                "@GEA@",
                &std::env::current_exe().map_or_else(|_| "gea".into(), |p| p.display().to_string()),
            )
            .replace("@APPS@", dos("Aplicaciones", "Applications")),
    };
    ejecutable(
        &d.hypr.join(LANZADOR),
        &format!(
            "#!/bin/sh\n# Menú de aplicaciones (dock y tecla Windows). No lo edites: se vuelve a crear.\n\
             PATH=\"/usr/local/bin:/usr/bin:$PATH:$HOME/.local/bin\"\n{cuerpo}\n"
        ),
    )
}

const GUION_LANZADOR: &str = r#"'@GEA@' apps 2>/dev/null && exit 0
pkill -x -u "$(id -u)" rofi && exit 0
if command -v rofi >/dev/null 2>&1; then
  exec rofi -no-config -modi drun -show drun -show-icons -display-drun '@APPS@' -drun-display-format '{name}' -theme '@V@/gea-lanzador.rasi'
fi
for l in "fuzzel" "wofi --show drun --allow-images" "nwg-drawer"; do
  command -v "${l%% *}" >/dev/null 2>&1 && exec $l
done"#;

const RASI: &str = r#"* { font: "sans 12"; background-color: transparent; text-color: @TEXTO@; }
window { fullscreen: true; background-color: @FONDO@e6; }
mainbox { children: [ inputbar, listview ]; padding: 7% 12%; spacing: 40px; }
inputbar { children: [ prompt, entry ]; spacing: 14px; padding: 14px 20px; border: 1px; border-color: @ACENTO@; border-radius: 16px; background-color: @PANEL@; margin: 0 25%; }
prompt { text-color: @ACENTO@; }
entry { placeholder: "@BUSCAR@"; placeholder-color: @TEXTO@80; }
listview { columns: 7; lines: 4; flow: horizontal; fixed-columns: true; spacing: 18px; scrollbar: false; }
element { orientation: vertical; padding: 18px 10px; spacing: 10px; border-radius: 16px; cursor: pointer; }
element selected { background-color: @ACENTO@40; border: 1px; border-color: @ACENTO@; }
element-icon { size: 64px; horizontal-align: 0.5; cursor: inherit; }
element-text { horizontal-align: 0.5; cursor: inherit; }
"#;

/// Arranca los paneles del tema que nadie haya arrancado ya, y el fondo si no hay ninguno.
fn escribir_paneles(repo_visible: &Path, plan: &Plan, d: &Destino) -> Result<(), String> {
    let motores: Vec<&str> = plan.motores.iter().map(|m| m.nombre).collect();
    // La carpeta de Quickshell que instala este tema, no otra que ya estuviera.
    let qs = plan
        .pasos
        .iter()
        .find_map(|p| {
            let rel = buscar_shell_qml(&p.origen)?;
            let config = d.visible.parent()?;
            let raiz = p.destino.ancestors().find(|a| a.ends_with(".config"));
            let destino = match raiz.and_then(|r| p.destino.strip_prefix(r).ok()) {
                Some(x) => config.join(x),
                None => p.destino.clone(),
            };
            Some(destino.join(rel))
        })
        .unwrap_or_default();
    let interfaz = interfaz_actual();
    // Nombre de tema sin comillas ni nada que pueda salirse del guion.
    let nombre = |c: &str| {
        interfaz
            .get(c)
            .map(|v| v.trim_matches('\'').to_string())
            .filter(|v| !v.contains(['\'', '"', '$', '`', '\\', '\n']))
            .unwrap_or_default()
    };
    ejecutable(
        &d.hypr.join(PANELES),
        &GUION_PANELES
            .replace("@ICONOS@", &nombre("icon-theme"))
            .replace("@CURSOR@", &nombre("cursor-theme"))
            .replace("@MOTORES@", &motores.join(" "))
            .replace("@REPO@", &repo_visible.to_string_lossy())
            .replace("@QS@", &qs.to_string_lossy())
            .replace("@V@", &d.visible.to_string_lossy()),
    )
}

/// Ruta relativa del `shell.qml` más superficial de una carpeta (hasta dos niveles).
fn buscar_shell_qml(dir: &Path) -> Option<PathBuf> {
    if dir.join("shell.qml").is_file() {
        return Some("shell.qml".into());
    }
    if !dir.ends_with("quickshell") {
        return None;
    }
    let mut hijos: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join("shell.qml"))
        .filter(|p| p.is_file())
        .collect();
    hijos.sort();
    hijos.first()?.strip_prefix(dir).ok().map(Path::to_path_buf)
}

const GUION_PANELES: &str = r#"#!/bin/sh
# Paneles del tema. No lo edites: Gea lo vuelve a crear.
PATH="/usr/local/bin:/usr/bin:$PATH:$HOME/.local/bin"
# Si un panel de Quickshell se cae, que no salte su aviso encima de un juego.
export QS_DISABLE_CRASH_HANDLER=1
C="$HOME/.config"
usa() { case " @MOTORES@ " in *" $1 "*) command -v "$2" >/dev/null 2>&1 ;; *) false ;; esac; }
corre() { pgrep -x -u "$(id -u)" "$1" >/dev/null 2>&1; }
sleep 2
# Si el tema pide iconos o un cursor que no están instalados, se quedan los tuyos.
esta() { for d in "$HOME/.local/share/icons" "$HOME/.icons" /usr/share/icons /usr/local/share/icons; do [ -d "$d/$1" ] && return 0; done; return 1; }
conserva() {
  v=$(gsettings get org.gnome.desktop.interface "$1" 2>/dev/null | tr -d "'")
  [ -n "$v" ] && [ -n "$2" ] && ! esta "$v" && gsettings set org.gnome.desktop.interface "$1" "$2"
}
conserva icon-theme '@ICONOS@'
conserva cursor-theme '@CURSOR@'
F=$(ls '@V@'/gea-fondo.* 2>/dev/null | head -n1)
if [ -n "$F" ] && ! corre hyprpaper && ! corre mpvpaper; then
  for b in awww swww; do
    command -v $b >/dev/null 2>&1 || continue
    corre $b-daemon || { $b-daemon & sleep 1; }
    $b query | grep -q 'image:' || $b img "$F"
    break
  done
fi
# Sin fondo propio del tema, vuelve el último que había: awww lo recuerda.
if ! corre awww-daemon && ! corre swww-daemon && ! corre hyprpaper && ! corre mpvpaper && ! corre swaybg; then
  for b in awww swww; do
    command -v $b-daemon >/dev/null 2>&1 && { $b-daemon >/dev/null 2>&1 & break; }
  done
fi
panel() { pgrep -a -u "$(id -u)" -x 'qs|quickshell' 2>/dev/null | grep -qv '/gea/escritorio$'; }
if usa Quickshell quickshell && ! panel; then
  # Algunos shells solo funcionan con su propio lanzador (`bin/mi-shell run`).
  for l in '@REPO@'/bin/*shell*; do
    [ -f "$l" ] && [ -x "$l" ] || continue
    timeout 10 "$l" init
    for o in run start; do
      "$l" $o &
      sleep 4
      panel && break 2
    done
  done
  panel || { [ -f '@QS@' ] && quickshell -p '@QS@' & }
fi
usa Waybar waybar && ! corre waybar && { waybar & }
if usa EWW eww && ! corre eww; then
  eww daemon; sleep 1
  for w in $(grep -rhoE '\(defwindow +[A-Za-z0-9_-]+' "$C/eww" | awk '{print $2}' | head -n4); do eww open "$w"; done
fi
usa AGS ags && ! corre ags && { ags run & }
usa Ignis ignis && ! corre ignis && { ignis init & }
usa Noctalia noctalia && ! corre noctalia && { noctalia & }
if usa pleamar pleamar && ! corre pleamar; then pleamar --autostart & fi
usa Mako mako && ! corre mako && { mako & }
wait
"#;

/// Traduce al español, con el glosario sin conexión, los textos de lo instalado.
pub fn traducir(carpeta: &Path) {
    let a = decoracion::cargar_ajustes(&decoracion::ruta_ajustes());
    if a.personales && crate::idioma::es_espanol() {
        let _ = traductor::aplicar_glosario_en_dir(carpeta, traductor::IdiomaDestino::Es);
    }
}

/// Instala el plan con copia de seguridad y le pone encima la capa de Gea. Si algo falla,
/// deja todo como estaba.
pub fn aplicar(
    repo: &Path,
    plan: &mut Plan,
    copia: &Path,
    dir_hw: Option<&Path>,
) -> Result<(PathBuf, Vec<String>), String> {
    let config = plan
        .pasos
        .iter()
        // También los que van más adentro, como `.config/quickshell/<tema>`.
        .find_map(|p| {
            p.destino
                .ancestors()
                .skip(1)
                .find(|d| d.ends_with(".config"))
        })
        .map(Path::to_path_buf);
    let tmp = match &config {
        Some(c) => base_para_panel(plan, c)?,
        None => None,
    };
    let r = instalar_con_capa(repo, plan, copia, dir_hw, config.as_deref());
    if let Some(t) = tmp {
        let _ = fs::remove_dir_all(t);
    }
    r
}

fn instalar_con_capa(
    repo: &Path,
    plan: &Plan,
    copia: &Path,
    dir_hw: Option<&Path>,
    config: Option<&Path>,
) -> Result<(PathBuf, Vec<String>), String> {
    // Antes de tocar nada: Hyprland recarga solo en cuanto cambia su archivo.
    let sesion = capturar_sesion();
    let creada = match dir_hw {
        Some(hw) => instalar::aplicar_con_hardware(plan, copia, hw)?.0,
        None => instalar::aplicar(plan, copia)?,
    };
    let _ = fondos_perfil::anotar_previos(&creada);
    let _ = crate::biblioteca::guardar_json(&creada.join(INTERFAZ), &interfaz_actual());
    let Some(config) = config else {
        return Ok((creada, Vec::new()));
    };
    let hypr = config.join("hypr");
    let resultado = (|| {
        for p in &plan.pasos {
            if p.destino.is_dir() {
                traducir(&p.destino);
            }
        }
        let avisos = if plan.pasos.iter().any(|p| p.destino == hypr) {
            let anterior = creada.join("hypr");
            escribir(
                repo,
                plan,
                &sesion,
                &Destino {
                    hypr: &hypr,
                    visible: &hypr,
                    anterior: Some(&anterior),
                    repo_visible: repo,
                    demo: false,
                },
            )?
        } else {
            Vec::new()
        };
        instalar::actualizar_hashes_instalados(&creada, config)?;
        Ok(avisos)
    })();
    match resultado {
        Ok(mut avisos) => {
            if plan.pasos.iter().any(|p| p.destino == hypr)
                && preview::ruta_socket_hyprland().is_some()
            {
                avisos.extend(poner_en_marcha(repo, config, &creada));
            }
            Ok((creada, avisos))
        }
        Err(e) => {
            let e: String = e;
            instalar::deshacer(&creada, config)
                .map_err(|x| format!("{e}. No se pudo revertir: {x}"))?;
            Err(format!("{e}. Se revirtieron los cambios."))
        }
    }
}

/// Al revertir, devuelve el shell y el dock que había.
pub fn restaurar_shell(copia: &Path) {
    if let Some(config) = instalar::destino_copia(copia) {
        relevo::restaurar(&config, copia);
        restaurar_interfaz(copia);
    }
}

/// Arranca en vivo el tema recién instalado, sin cerrar la sesión.
fn poner_en_marcha(repo: &Path, config: &Path, copia: &Path) -> Vec<String> {
    let mut avisos = Vec::new();
    crate::estilo::olvidar_colores();
    if let Err(e) = relevo::apagar_y_anotar(config, copia) {
        avisos.push(e);
    }
    let ok = preview::hyprland_enviar("reload").and_then(|_| {
        std::thread::sleep(std::time::Duration::from_millis(700));
        preview::hyprland_enviar(&format!(
            "eval hl.env(\"{0}\", \"1\"); for _, f in ipairs(gea_inicio or {{}}) do pcall(f) end; hl.env(\"{0}\", \"\")",
            relevo::MARCA
        ))
    });
    if let Err(e) = ok {
        avisos.push(format!(
            "{} ({e})",
            dos(
                "Cierra la sesión y vuelve a entrar para ver el tema completo.",
                "Log out and back in to see the whole theme."
            )
        ));
    }
    let quiere = decoracion::cargar_ajustes(&decoracion::ruta_ajustes()).fondo_del_tema;
    if let Some(f) = crate::vista_aislada::fondo_del_tema(repo).filter(|_| quiere) {
        let todos = std::collections::BTreeMap::from([("*".to_string(), f)]);
        avisos.extend(fondos_perfil::aplicar(&todos));
    }
    avisos
}

/// Un tema que solo trae panel necesita un Hyprland limpio debajo, sin el shell anterior.
fn base_para_panel(plan: &mut Plan, config: &Path) -> Result<Option<PathBuf>, String> {
    let destino = config.join("hypr");
    let con_panel = plan.motores.iter().any(|m| m.nombre != "Rofi");
    if !con_panel
        || plan.pasos.iter().any(|p| p.destino == destino)
        || !destino.join("hyprland.lua").is_file()
        || preview::ruta_socket_hyprland().is_none()
    {
        return Ok(None);
    }
    let tmp = crate::rutas::dir_cache().join(format!("base-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let hypr = tmp.join("hypr");
    fs::create_dir_all(&hypr).map_err(|e| e.to_string())?;
    fs::copy(
        crate::vista_aislada::API_HYPRLAND,
        hypr.join("hyprland.lua"),
    )
    .map_err(|e| e.to_string())?;
    // Bloqueo de pantalla e inactividad no son del shell: se conservan.
    for f in ["hyprlock.conf", "hypridle.conf"] {
        let _ = fs::copy(destino.join(f), hypr.join(f));
    }
    plan.pasos.push(instalar::Paso {
        origen: hypr,
        destino,
        reemplaza: true,
    });
    Ok(Some(tmp))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn convierte_la_sesion_en_lua() {
        assert_eq!(
            linea_opcion("kb_layout", &json!({"str": "es", "set": true})).unwrap(),
            "hl.config({ input = { kb_layout = \"es\" } })"
        );
        assert!(linea_opcion("accel_profile", &json!({"str": "[[EMPTY]]", "set": true})).is_none());
        assert!(
            linea_opcion("numlock_by_default", &json!({"bool": false, "set": false})).is_none()
        );
        assert_eq!(
            linea_monitor(&json!({"name":"DP-1","width":2560,"height":1440,"refreshRate":59.951,"x":1920,"y":0,"scale":1,"transform":0})).unwrap(),
            "hl.monitor({ output = \"DP-1\", mode = \"2560x1440@59.951\", position = \"1920x0\", scale = 1, transform = 0 })"
        );
    }

    #[test]
    fn la_capa_conserva_lo_del_usuario_y_se_engancha_una_vez() {
        let d = std::env::temp_dir().join(format!("gea-capa-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (repo, hypr, antes) = (d.join("repo"), d.join("hypr"), d.join("antes"));
        for c in [&repo.join(".config/hypr"), &hypr, &antes] {
            fs::create_dir_all(c).unwrap();
        }
        fs::write(repo.join(".config/hypr/hyprland.lua"), "-- tema\n").unwrap();
        fs::write(hypr.join("hyprland.lua"), "-- tema\n").unwrap();
        fs::write(antes.join("mis-ajustes.lua"), "-- mio\n").unwrap();
        let plan = instalar::planificar(&repo, &d.join("cfg")).unwrap();
        let sesion = Sesion {
            generales: vec!["hl.env(\"LANG\", \"es_ES.UTF-8\")".into()],
            monitores: vec!["hl.monitor({ output = \"DP-1\" })".into()],
        };
        let destino = Destino {
            hypr: &hypr,
            visible: &hypr,
            anterior: Some(&antes),
            repo_visible: &repo,
            demo: false,
        };
        for _ in 0..2 {
            escribir(&repo, &plan, &sesion, &destino).unwrap();
        }
        let capa = fs::read_to_string(hypr.join(CAPA)).unwrap();
        assert!(capa.contains("es_ES.UTF-8") && capa.contains("DP-1"));
        assert!(capa.contains("\"pleamar\"") && capa.contains(PERSONAL));
        assert_eq!(fs::read_to_string(hypr.join(PERSONAL)).unwrap(), "-- mio\n");
        let principal = fs::read_to_string(hypr.join("hyprland.lua")).unwrap();
        assert_eq!(principal.matches(CAPA).count(), 1);
        assert_eq!(principal.matches("-- gea-inicio").count(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn encuentra_el_menu_de_aplicaciones_del_tema() {
        assert!(lanzador_del_tema("hl.bind(\"A\", hl.dsp.exec_cmd(\"kitty\"))").is_none());
        assert_eq!(
            lanzador_del_tema("hl.bind(\"SUPER\", hl.dsp.global(\"x:launcher\"))").as_deref(),
            Some("hyprctl dispatch 'hl.dsp.global(\"x:launcher\")'")
        );
    }
}
