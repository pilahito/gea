//! Comprobador de binarios y fuentes (*Nerd Fonts*) referenciados por un perfil o repositorio.
//!
//! Análisis estrictamente de solo lectura: nunca ejecuta scripts, respeta `symlink_metadata()`
//! y solo sugiere comandos informativos según el gestor de paquetes detectado (nunca `sudo`).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const BINARIOS_CONOCIDOS: &[&str] = &[
    "waybar",
    "quickshell",
    "eww",
    "ags",
    "rofi",
    "wofi",
    "fuzzel",
    "swww",
    "hyprpaper",
    "dunst",
    "swaync",
    "mako",
    "grim",
    "slurp",
    "wl-copy",
    "cliphist",
    "cava",
    "kitty",
    "fish",
    "matugen",
    "wallust",
    "nwg-dock-hyprland",
    "swaybg",
    "polybar",
    "mandara",
    "monstar",
    "dfiles",
    "helix",
    "starship",
    "awww",
    "mpvpaper",
];

const MAX_ARCHIVOS: usize = 600;
const MAX_TAMANO: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformeDependencias {
    pub binarios_faltan: Vec<String>,
    pub fuentes_faltan: Vec<String>,
    pub gestor: Option<String>,
    pub comando_sugerido: Option<String>,
}

impl InformeDependencias {
    pub fn todo_listo(&self) -> bool {
        self.binarios_faltan.is_empty() && self.fuentes_faltan.is_empty()
    }
}

/// Detecta el gestor de paquetes disponible en `PATH`.
pub fn detectar_gestor_en(disponibles: &[String]) -> Option<String> {
    ["paru", "yay", "pacman", "dnf", "apt"]
        .into_iter()
        .find(|g| disponibles.iter().any(|d| d == g))
        .map(String::from)
}

pub fn detectar_gestor() -> Option<String> {
    let disponibles: Vec<String> = ["paru", "yay", "pacman", "dnf", "apt"]
        .into_iter()
        .filter(|g| existe_en_path(g))
        .map(String::from)
        .collect();
    detectar_gestor_en(&disponibles)
}

/// Genera un comando meramente informativo para instalar paquetes faltantes.
pub fn comando_sugerido(gestor: Option<&str>, binarios: &[String]) -> Option<String> {
    if binarios.is_empty() {
        return None;
    }
    let lista = binarios.join(" ");
    let g = gestor?;
    let cmd = match g {
        "paru" => format!("paru -S {lista}"),
        "yay" => format!("yay -S {lista}"),
        "pacman" => format!("sudo pacman -S {lista}"),
        "dnf" => format!("sudo dnf install {lista}"),
        "apt" => format!("sudo apt install {lista}"),
        _ => return None,
    };
    Some(cmd)
}

fn es_token_ejecutable(linea: &str, bin: &str) -> bool {
    let mut resto = linea;
    while let Some(pos) = resto.find(bin) {
        let antes_ok = pos == 0
            || !resto[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        let fin = pos + bin.len();
        let despues_ok = fin == resto.len()
            || !resto[fin..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
        if antes_ok && despues_ok {
            return true;
        }
        resto = &resto[fin..];
    }
    false
}

/// Extrae nombres de binarios conocidos referenciados en texto de configuración.
pub fn extraer_binarios(texto: &str) -> BTreeSet<String> {
    let mut hallados = BTreeSet::new();
    for cruda in texto.lines() {
        let l = cruda.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") || l.starts_with("/*") {
            continue;
        }
        for bin in BINARIOS_CONOCIDOS {
            if es_token_ejecutable(l, bin) {
                hallados.insert((*bin).to_string());
            }
        }
    }
    hallados
}

fn limpiar_nombre_fuente(cruda: &str) -> Option<String> {
    let mut s = cruda
        .trim()
        .trim_end_matches(';')
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string();
    // En CSS `font-family: "JetBrainsMono Nerd Font", monospace;` nos quedamos con la primera válida.
    if let Some((primera, _)) = s.split_once(',') {
        s = primera
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
    }
    let low = s.to_ascii_lowercase();
    if s.is_empty()
        || s.len() > 80
        || matches!(
            low.as_str(),
            "sans-serif" | "serif" | "monospace" | "system-ui" | "inherit" | "initial" | "auto"
        )
    {
        return None;
    }
    // Filtra tamaños añadidos en `font = JetBrainsMono Nerd Font 12`.
    let palabras: Vec<&str> = s.split_whitespace().collect();
    if palabras.len() > 1 && palabras.last().is_some_and(|p| p.parse::<f32>().is_ok()) {
        s = palabras[..palabras.len() - 1].join(" ");
    }
    (!s.is_empty()).then_some(s)
}

/// Extrae nombres de fuentes declaradas en CSS, TOML, CONF o mencionadas como Nerd Font.
pub fn extraer_fuentes(texto: &str) -> BTreeSet<String> {
    let mut fuentes = BTreeSet::new();
    for cruda in texto.lines() {
        let l = cruda.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
            continue;
        }
        let low = l.to_ascii_lowercase();
        for pref in [
            "font-family:",
            "font_family =",
            "font_family=",
            "font =",
            "font=",
        ] {
            if let Some(pos) = low.find(pref) {
                let valor = &l[pos + pref.len()..];
                if let Some(nombre) = limpiar_nombre_fuente(valor) {
                    fuentes.insert(nombre);
                }
            }
        }
        if low.contains("nerd font") {
            if let Some(entre_comillas) = l
                .split('"')
                .find(|seg| seg.to_ascii_lowercase().contains("nerd font"))
            {
                if let Some(nombre) = limpiar_nombre_fuente(entre_comillas) {
                    fuentes.insert(nombre);
                }
            }
        }
    }
    fuentes
}

fn es_ext_config(nombre: &str) -> bool {
    let l = nombre.to_ascii_lowercase();
    matches!(l.as_str(), "config" | "init" | "bspwmrc" | "hyprland.conf")
        || l.ends_with(".conf")
        || l.ends_with(".lua")
        || l.ends_with(".kdl")
        || l.ends_with(".css")
        || l.ends_with(".toml")
        || l.ends_with(".json")
        || l.ends_with(".jsonc")
        || l.ends_with(".ini")
        || l.ends_with(".rasi")
        || l.ends_with(".yuck")
        || l.ends_with(".qml")
}

/// Escanea solo archivos regulares de configuración dentro de `raiz` (sin seguir enlaces simbólicos).
pub fn escanear_referencias(raiz: &Path) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut bins = BTreeSet::new();
    let mut fuentes = BTreeSet::new();
    let mut pila = vec![(raiz.to_path_buf(), 0u8)];
    let mut vistos = 0usize;

    while let Some((dir, prof)) = pila.pop() {
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            if vistos >= MAX_ARCHIVOS {
                return (bins, fuentes);
            }
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let nombre = e.file_name().to_string_lossy().into_owned();
            if meta.is_dir() {
                if prof < 5 && nombre != ".git" {
                    pila.push((p, prof + 1));
                }
                continue;
            }
            if !meta.is_file() || meta.len() > MAX_TAMANO || !es_ext_config(&nombre) {
                continue;
            }
            vistos += 1;
            if let Ok(texto) = fs::read_to_string(&p) {
                bins.extend(extraer_binarios(&texto));
                fuentes.extend(extraer_fuentes(&texto));
            }
        }
    }
    (bins, fuentes)
}

fn existe_en_path(bin: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|d| d.join(bin).is_file())
}

fn fuentes_instaladas_sistema() -> Vec<String> {
    let Ok(out) = Command::new("fc-list").args([":", "family"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .flat_map(|l| l.split(','))
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Compara referencias detectadas contra listas inyectadas de binarios y fuentes instaladas.
pub fn evaluar_dependencias(
    binarios_ref: &BTreeSet<String>,
    fuentes_ref: &BTreeSet<String>,
    binarios_presentes: &[String],
    fuentes_presentes: &[String],
    gestor: Option<String>,
) -> InformeDependencias {
    let binarios_faltan: Vec<String> = binarios_ref
        .iter()
        .filter(|b| !binarios_presentes.iter().any(|p| p == *b))
        .cloned()
        .collect();
    let fuentes_low: Vec<String> = fuentes_presentes
        .iter()
        .map(|f| f.trim().to_ascii_lowercase())
        .collect();
    let fuentes_faltan: Vec<String> = fuentes_ref
        .iter()
        .filter(|f| {
            let buscada = f.to_ascii_lowercase();
            !fuentes_low
                .iter()
                .any(|inst| inst == &buscada || inst.contains(&buscada))
        })
        .cloned()
        .collect();
    let cmd = comando_sugerido(gestor.as_deref(), &binarios_faltan);
    InformeDependencias {
        binarios_faltan,
        fuentes_faltan,
        gestor,
        comando_sugerido: cmd,
    }
}

/// Analiza un repositorio local en solo lectura y comprueba binarios en `PATH` y fuentes con `fc-list`.
pub fn analizar_repo(raiz: &Path) -> InformeDependencias {
    let (bins, fuentes) = escanear_referencias(raiz);
    let presentes_bin: Vec<String> = bins.iter().filter(|b| existe_en_path(b)).cloned().collect();
    let presentes_fuentes = if fuentes.is_empty() {
        Vec::new()
    } else {
        fuentes_instaladas_sistema()
    };
    let gestor = detectar_gestor();
    evaluar_dependencias(&bins, &fuentes, &presentes_bin, &presentes_fuentes, gestor)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn extrae_binarios_y_fuentes_y_genera_informe() {
        let conf = r#"
# comentario con cava y rofi que debe ignorarse
exec-once = waybar
exec-once = dunst &
bind = SUPER, D, exec, rofi -show drun
font_family = "JetBrainsMono Nerd Font"
font = "Inter 11"
"#;
        let css = r#"* { font-family: "FiraCode Nerd Font", monospace; }"#;
        let mut bins = extraer_binarios(conf);
        bins.extend(extraer_binarios(css));
        assert!(bins.contains("waybar") && bins.contains("dunst") && bins.contains("rofi"));
        assert!(!bins.contains("cava"));

        let mut fuentes = extraer_fuentes(conf);
        fuentes.extend(extraer_fuentes(css));
        assert!(fuentes.contains("JetBrainsMono Nerd Font"));
        assert!(fuentes.contains("Inter"));
        assert!(fuentes.contains("FiraCode Nerd Font"));

        let informe = evaluar_dependencias(
            &bins,
            &fuentes,
            &["waybar".into()],
            &["inter".into()],
            detectar_gestor_en(&["paru".into(), "pacman".into()]),
        );
        assert_eq!(informe.gestor.as_deref(), Some("paru"));
        assert_eq!(informe.binarios_faltan, vec!["dunst", "rofi"]);
        assert_eq!(
            informe.fuentes_faltan,
            vec!["FiraCode Nerd Font", "JetBrainsMono Nerd Font"]
        );
        assert_eq!(
            informe.comando_sugerido.as_deref(),
            Some("paru -S dunst rofi")
        );
    }

    #[cfg(unix)]
    #[test]
    fn escaneo_no_sigue_symlinks() {
        let base = std::env::temp_dir().join(format!("gea-deps-sym-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let fuera = base.join("fuera.conf");
        let repo = base.join("repo");
        fs::create_dir_all(&repo).unwrap();
        fs::write(&fuera, "exec-once = matugen\n").unwrap();
        std::os::unix::fs::symlink(&fuera, repo.join("hyprland.conf")).unwrap();
        let (bins, _) = escanear_referencias(&repo);
        assert!(!bins.contains("matugen"));
        fs::remove_dir_all(base).unwrap();
    }
}
