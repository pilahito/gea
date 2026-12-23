//! Detección declarativa de componentes: evidencia, nunca ejecución del dotfile.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    NoDetectado,
    Indicio,
    Declarado,
    DesactivadoDeclarado,
    Conflicto,
    Activo,
    Inactivo,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Componente {
    pub estado: Estado,
    pub evidencias: Vec<String>,
}
impl Default for Componente {
    fn default() -> Self {
        Self {
            estado: Estado::NoDetectado,
            evidencias: vec![],
        }
    }
}
impl Componente {
    fn anotar(&mut self, estado: Estado, evidencia: String) {
        if self.evidencias.len() < 12 && !self.evidencias.contains(&evidencia) {
            self.evidencias.push(evidencia);
        }
        self.estado = match (self.estado, estado) {
            (Estado::Conflicto, _)
            | (_, Estado::Conflicto)
            | (Estado::Declarado, Estado::DesactivadoDeclarado)
            | (Estado::DesactivadoDeclarado, Estado::Declarado) => Estado::Conflicto,
            (Estado::NoDetectado, e) | (Estado::Indicio, e) => e,
            (e, _) => e,
        };
    }
}
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Informe {
    pub dock: Componente,
    pub botones: Componente,
    pub barra_tareas: Componente,
    pub shells: Vec<String>,
    pub formato_chezmoi: bool,
    pub recorrido_incompleto: bool,
    pub vitreus_centrado: Option<bool>,
    pub iris: Option<bool>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifiesto {
    version: u32,
    dock: Option<bool>,
    botones: Option<bool>,
    barra_tareas: Option<bool>,
}
fn archivo_real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}
fn dir_real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}
fn leer(p: &Path, max: u64) -> Option<String> {
    let m = fs::symlink_metadata(p).ok()?;
    if !m.is_file() || m.len() > max {
        return None;
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(p)
        .ok()?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > max {
        return None;
    }
    String::from_utf8(bytes).ok()
}
pub fn es_chezmoi(raiz: &Path) -> bool {
    dir_real(&raiz.join("dot_config"))
        && (archivo_real(&raiz.join(".chezmoiignore"))
            || dir_real(&raiz.join(".chezmoitemplates"))
            || archivo_real(&raiz.join(".chezmoi.toml.tmpl"))
            || archivo_real(&raiz.join(".chezmoi.yaml.tmpl")))
}
fn relativo(raiz: &Path, p: &Path) -> String {
    p.strip_prefix(raiz)
        .unwrap_or(p)
        .to_string_lossy()
        .chars()
        .take(240)
        .collect()
}
fn shell(i: &mut Informe, n: &str) {
    if !i.shells.iter().any(|s| s == n) {
        i.shells.push(n.into())
    }
}
fn declarado(b: bool) -> Estado {
    if b {
        Estado::Declarado
    } else {
        Estado::DesactivadoDeclarado
    }
}
// Interpreta únicamente un literal enabled dentro de [dock]; no evalúa TOML ni Go templates.
fn dock_toml(t: &str) -> Option<bool> {
    let mut dock = false;
    let mut v = None;
    for l in t.lines() {
        let l = l.split('#').next()?.trim();
        if l.starts_with('[') {
            dock = l == "[dock]";
            continue;
        }
        if dock {
            if let Some((k, x)) = l.split_once('=') {
                if k.trim() == "enabled" {
                    let b = match x.trim() {
                        "true" => true,
                        "false" => false,
                        _ => return None,
                    };
                    if v.replace(b).is_some() {
                        return None;
                    }
                }
            }
        }
    }
    v
}
pub fn analizar(raiz: &Path) -> Result<Informe, String> {
    if !dir_real(raiz) {
        return Err(
            "Selecciona una carpeta real existente / Select an existing real directory".into(),
        );
    }
    let mut r = Informe {
        formato_chezmoi: es_chezmoi(raiz),
        ..Informe::default()
    };
    let m = raiz.join(".gea/componentes.json");
    // No atravesar el directorio de manifiesto si es symlink.
    if dir_real(&raiz.join(".gea")) && archivo_real(&m) {
        match leer(&m, 16 * 1024).and_then(|s| serde_json::from_str::<Manifiesto>(&s).ok()) {
            Some(m) if m.version == 1 => {
                for (v, c) in [
                    (m.dock, &mut r.dock),
                    (m.botones, &mut r.botones),
                    (m.barra_tareas, &mut r.barra_tareas),
                ] {
                    if let Some(b) = v {
                        c.anotar(declarado(b), ".gea/componentes.json".into())
                    }
                }
            }
            _ => r.recorrido_incompleto = true,
        }
    }
    let mut cola = vec![(raiz.to_path_buf(), 0)];
    let mut total = 0usize;
    while let Some((d, n)) = cola.pop() {
        let Ok(rd) = fs::read_dir(&d) else {
            r.recorrido_incompleto = true;
            continue;
        };
        for e in rd {
            total += 1;
            if total > 12000 {
                r.recorrido_incompleto = true;
                return Ok(r);
            }
            let Ok(e) = e else {
                r.recorrido_incompleto = true;
                continue;
            };
            let Ok(tipo) = e.file_type() else {
                r.recorrido_incompleto = true;
                continue;
            };
            let p = e.path();
            let nombre = e.file_name().to_string_lossy().to_string();
            if tipo.is_dir() {
                if matches!(
                    nombre.as_str(),
                    ".git"
                        | ".github"
                        | ".gea"
                        | "node_modules"
                        | "target"
                        | "assets"
                        | "screenshots"
                        | "wallpapers"
                ) {
                    continue;
                }
                if n < 7 {
                    cola.push((p, n + 1))
                } else {
                    r.recorrido_incompleto = true
                }
                continue;
            }
            if !tipo.is_file() {
                continue;
            }
            let padre = d.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ruta = relativo(raiz, &p);
            if nombre == "dock.luau"
                && padre == "logic"
                && d.parent()
                    .is_some_and(|p| archivo_real(&p.join("vitreus.plm")))
                && leer(&p, 128 * 1024)
                    .is_some_and(|s| s.contains("cdk_show_toggle") && s.contains("cdk_pins"))
            {
                shell(&mut r, "Vitreus");
                r.dock.anotar(Estado::Declarado, ruta);
                continue;
            }
            if padre == "noctalia"
                && matches!(
                    nombre.as_str(),
                    "dock.toml"
                        | "dock.toml.tmpl"
                        | "settings.toml"
                        | "settings.toml.tmpl"
                        | "settings.json"
                )
            {
                shell(&mut r, "Noctalia");
                let Some(t) = leer(&p, 512 * 1024) else {
                    r.recorrido_incompleto = true;
                    continue;
                };
                let valor = if nombre.ends_with(".json") {
                    serde_json::from_str::<serde_json::Value>(&t)
                        .ok()
                        .and_then(|v| v.get("dock")?.get("enabled")?.as_bool())
                } else {
                    dock_toml(&t)
                };
                if let Some(v) = valor {
                    r.dock.anotar(declarado(v), ruta)
                } else if nombre.starts_with("dock.") {
                    r.dock.anotar(Estado::Indicio, ruta)
                }
                continue;
            }
            if padre == "waybar"
                && matches!(nombre.as_str(), "config" | "config.json" | "config.jsonc")
            {
                shell(&mut r, "Waybar");
                if leer(&p, 512 * 1024).is_some_and(|s| s.contains("\"wlr/taskbar\"")) {
                    r.barra_tareas.anotar(Estado::Indicio, ruta)
                }
                continue;
            }
            if matches!(
                padre,
                "plank" | "cairo-dock" | "nwg-dock" | "nwg-dock-hyprland" | "latte"
            ) && (nombre.ends_with(".conf")
                || nombre.ends_with(".ini")
                || nombre.ends_with(".dockitem")
                || nombre.ends_with(".json"))
            {
                r.dock.anotar(Estado::Indicio, ruta);
                continue;
            }
            if nombre.eq_ignore_ascii_case("dock.qml")
                && leer(&p, 512 * 1024)
                    .is_some_and(|s| s.contains("PanelWindow") || s.contains("DockWindow"))
            {
                r.dock.anotar(Estado::Indicio, ruta.clone());
            }
            if nombre == "kwinrc"
                && leer(&p, 512 * 1024).is_some_and(|s| {
                    s.lines().any(|l| {
                        l.starts_with("ButtonsOnLeft=") || l.starts_with("ButtonsOnRight=")
                    })
                })
            {
                r.botones.anotar(Estado::Indicio, ruta);
                continue;
            }
            if nombre == "xfwm4.xml"
                && leer(&p, 512 * 1024).is_some_and(|s| s.contains("button_layout"))
            {
                r.botones.anotar(Estado::Indicio, ruta);
                continue;
            }
            if (padre == "hypr" || nombre.to_lowercase().contains("hyprbars"))
                && (nombre.ends_with(".lua")
                    || nombre.ends_with(".conf")
                    || nombre.ends_with(".lua.tmpl"))
                && leer(&p, 512 * 1024).is_some_and(|s| {
                    s.lines().any(|l| {
                        let l = l.trim_start();
                        !l.starts_with('#') && !l.starts_with("--") && l.contains("hyprbars")
                    })
                })
            {
                r.botones.anotar(Estado::Indicio, ruta)
            }
        }
    }
    r.shells.sort();
    Ok(r)
}
fn comando(programa: &str, args: &[&str]) -> Option<String> {
    // GNU timeout limita la espera; nunca ejecutar comandos de un repositorio.
    let r = Command::new("timeout")
        .args(["3s", programa])
        .args(args)
        .output()
        .ok()?;
    if !r.status.success() || r.stdout.len() > 128 * 1024 {
        return None;
    }
    String::from_utf8(r.stdout).ok()
}
fn hecho_vitreus(clave: &str) -> Option<bool> {
    let s = comando("pleamar", &["--say", "vitreus", &format!("get {clave}")])?;
    match s.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
pub fn sesion() -> Informe {
    let mut r = Informe::default();
    if let Some(on) = hecho_vitreus("cdk_on") {
        shell(&mut r, "Vitreus");
        r.dock.anotar(
            if on { Estado::Activo } else { Estado::Inactivo },
            "Vitreus: cdk_on".into(),
        );
        r.vitreus_centrado = hecho_vitreus("dock_mid");
        r.iris = hecho_vitreus("iris_on");
    }
    if crate::ventanas::disponible() {
        if let Some(s) = comando("hyprctl", &["plugin", "list"]) {
            // Solo indica presencia del plugin, no que todos los clientes tengan botones.
            if s.to_lowercase().contains("hyprbars") {
                r.botones
                    .anotar(Estado::Indicio, "Hyprland: hyprbars".into())
            } else if s.trim() == "no plugins loaded" {
                r.botones
                    .evidencias
                    .push("Hyprland: no plugins loaded".into())
            }
        }
    }
    r
}
/// Activa el dock nativo únicamente si la API viva confirma que estaba apagado.
/// Solo llamar tras aprobación explícita. No instala un segundo dock.
pub fn activar_vitreus() -> Result<(), String> {
    match hecho_vitreus("cdk_on") {
        Some(true) => return Ok(()),
        Some(false) => {}
        None => return Err("Vitreus no disponible / Vitreus unavailable".into()),
    }
    let h = std::env::var_os("HOME").ok_or("HOME")?;
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or(PathBuf::from(h).join(".local/share"));
    let p = base.join("pleamar/vitreus/dock-pins.json");
    let anterior =
        leer(&p, 256 * 1024).ok_or("No se pudo leer una copia segura / Cannot back up the dock")?;
    let datos = crate::biblioteca::ruta_datos().with_file_name("copias-vitreus");
    fs::create_dir_all(&datos).map_err(|e| e.to_string())?;
    let f = datos.join(format!(
        "dock-pins-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    use std::io::Write;
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(f)
        .and_then(|mut f| {
            f.write_all(anterior.as_bytes())?;
            f.sync_all()
        })
        .map_err(|e| e.to_string())?;
    // Evita invertir un ajuste que cambió mientras se hacía la copia.
    if hecho_vitreus("cdk_on") == Some(false) {
        comando("pleamar", &["--say", "vitreus", "emit cdk_show_toggle"])
            .ok_or("Error al activar dock / Could not enable dock")?;
    }
    if hecho_vitreus("cdk_on") == Some(true) {
        Ok(())
    } else {
        Err("No se verificó la activación / Activation not verified".into())
    }
}
impl Estado {
    pub fn texto(self, l: crate::idioma::Idioma) -> &'static str {
        match self {
            Self::NoDetectado => l.elegir(
                "No detectado (no demuestra ausencia)",
                "Not detected (not proof of absence)",
                "Não detetado (não prova ausência)",
                "Non détecté (absence non prouvée)",
            ),
            Self::Indicio => l.elegir(
                "Indicio; necesita comprobación",
                "Evidence; needs verification",
                "Indício; requer verificação",
                "Indice ; à vérifier",
            ),
            Self::Declarado => l.elegir(
                "Presente en la configuración",
                "Present in configuration",
                "Presente na configuração",
                "Présent dans la configuration",
            ),
            Self::DesactivadoDeclarado => l.elegir(
                "Desactivado en la configuración",
                "Disabled in configuration",
                "Desativado na configuração",
                "Désactivé dans la configuration",
            ),
            Self::Conflicto => l.elegir(
                "Evidencias contradictorias",
                "Conflicting evidence",
                "Indícios contraditórios",
                "Indices contradictoires",
            ),
            Self::Activo => l.elegir(
                "Activo en sesión",
                "Active in session",
                "Ativo na sessão",
                "Actif dans la session",
            ),
            Self::Inactivo => l.elegir(
                "Inactivo en sesión",
                "Inactive in session",
                "Inativo na sessão",
                "Inactif dans la session",
            ),
        }
    }
}
impl Informe {
    pub fn texto(&self, l: crate::idioma::Idioma) -> String {
        let mut v = vec![];
        if !self.shells.is_empty() {
            v.push(format!(
                "{}: {}",
                l.elegir(
                    "Shell detectado",
                    "Shell detected",
                    "Shell detetada",
                    "Shell détecté"
                ),
                self.shells.join(", ")
            ));
        }
        for (n, c) in [
            (l.elegir("Dock", "Dock", "Dock", "Dock"), &self.dock),
            (
                l.elegir(
                    "Botones de ventana",
                    "Window controls",
                    "Botões da janela",
                    "Boutons de fenêtre",
                ),
                &self.botones,
            ),
            (
                l.elegir(
                    "Barra de tareas",
                    "Taskbar",
                    "Barra de tarefas",
                    "Barre des tâches",
                ),
                &self.barra_tareas,
            ),
        ] {
            v.push(format!("\n{n}: {}", c.estado.texto(l)));
            for e in &c.evidencias {
                v.push(format!("  • {e}"))
            }
        }
        let bool_txt = |b| {
            if b {
                l.elegir("Sí", "Yes", "Sim", "Oui")
            } else {
                l.elegir("No", "No", "Não", "Non")
            }
        };
        if let Some(b) = self.vitreus_centrado {
            v.push(format!(
                "{}: {}",
                l.elegir(
                    "Dock centrado",
                    "Centered dock",
                    "Dock centrado",
                    "Dock centré"
                ),
                bool_txt(b)
            ))
        }
        if let Some(b) = self.iris {
            v.push(format!("Iris: {}", bool_txt(b)))
        }
        if self.formato_chezmoi {
            v.push(l.elegir("Formato Chezmoi: contiene plantillas. No se copiará como una configuración materializada.","Chezmoi source: contains templates. It is not a ready-to-copy configuration.","Formato Chezmoi: contém modelos. Não será copiado como configuração pronta.","Source Chezmoi : contient des modèles. Ne sera pas copiée comme configuration prête.").into())
        }
        if self.recorrido_incompleto {
            v.push(
                l.elegir(
                    "Análisis parcial: límite de lectura o archivo no válido.",
                    "Partial scan: read limit or invalid file.",
                    "Análise parcial: limite de leitura ou ficheiro inválido.",
                    "Analyse partielle : limite de lecture ou fichier invalide.",
                )
                .into(),
            )
        }
        if matches!(self.dock.estado, Estado::Declarado | Estado::Activo) {
            v.push(
                l.elegir(
                    "Conservar el dock existente; no duplicarlo.",
                    "Keep the existing dock; do not duplicate it.",
                    "Manter o dock existente; não duplicar.",
                    "Conserver le dock existant ; ne pas le dupliquer.",
                )
                .into(),
            )
        } else if self.shells.iter().any(|s| s == "Noctalia") {
            v.push(
                l.elegir(
                    "Noctalia: revisar Ajustes → Dock (documentación oficial v5).",
                    "Noctalia: check Settings → Dock (official v5 documentation).",
                    "Noctalia: rever Definições → Dock (documentação v5).",
                    "Noctalia : vérifier Paramètres → Dock (documentation v5).",
                )
                .into(),
            )
        } else if self.dock.estado == Estado::Inactivo && self.shells.iter().any(|s| s == "Vitreus")
        {
            v.push(
                l.elegir(
                    "Vitreus: se puede activar su dock nativo con confirmación.",
                    "Vitreus: its native dock can be enabled with confirmation.",
                    "Vitreus: pode ativar o dock nativo após confirmação.",
                    "Vitreus : activer le dock natif après confirmation.",
                )
                .into(),
            )
        } else {
            v.push(
                l.elegir(
                    "Dock: comprobar el shell antes de añadir otro.",
                    "Dock: verify the shell before adding one.",
                    "Dock: verificar a shell antes de adicionar outro.",
                    "Dock : vérifier le shell avant d'en ajouter un.",
                )
                .into(),
            )
        }
        v.push(l.elegir("Los controles de cada aplicación dependen del cliente y del compositor. No se inyectarán decoraciones duplicadas.","Per-app controls depend on the client and compositor. Duplicate decorations will not be injected.","Os controlos de cada aplicação dependem do cliente e compositor. Não serão duplicados.","Les boutons dépendent du client et du compositeur. Aucune décoration en double ne sera injectée.").into());
        v.join("\n")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn repo(n: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("gea-componentes-{}-{n}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn escribir(p: &Path, n: &str, s: &str) {
        let p = p.join(n);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap()
    }
    #[test]
    fn detecta_noctalia_chezmoi_sin_expandir_plantillas() {
        let p = repo("noctalia");
        escribir(&p, ".chezmoiignore", "");
        escribir(
            &p,
            "dot_config/noctalia/dock.toml.tmpl",
            "[dock]\nenabled = true\n{{ output \"evil\" }}",
        );
        let r = analizar(&p).unwrap();
        assert!(r.formato_chezmoi);
        assert_eq!(r.dock.estado, Estado::Declarado);
        assert_eq!(r.botones.estado, Estado::NoDetectado);
        assert!(crate::instalar::planificar(&p, &p.join("destino")).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn no_confunde_barra_y_dock() {
        let p = repo("waybar");
        escribir(
            &p,
            ".config/waybar/config.jsonc",
            r#"{"modules-left":["wlr/taskbar"]}"#,
        );
        let r = analizar(&p).unwrap();
        assert_eq!(r.barra_tareas.estado, Estado::Indicio);
        assert_eq!(r.dock.estado, Estado::NoDetectado);
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn manifiesto_conflictivo_no_habilita() {
        let p = repo("conflicto");
        escribir(&p, ".gea/componentes.json", r#"{"version":1,"dock":false}"#);
        escribir(&p, ".config/noctalia/dock.toml", "[dock]\nenabled = true");
        assert_eq!(analizar(&p).unwrap().dock.estado, Estado::Conflicto);
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn desactivado_explicito() {
        let p = repo("off");
        escribir(
            &p,
            ".config/noctalia/dock.toml",
            "[dock]\nenabled = false\n[otro]\nenabled = true",
        );
        assert_eq!(
            analizar(&p).unwrap().dock.estado,
            Estado::DesactivadoDeclarado
        );
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn no_sigue_enlaces() {
        let p = repo("link");
        let fuera = repo("exterior");
        escribir(&fuera, "noctalia/dock.toml", "[dock]\nenabled=true");
        std::os::unix::fs::symlink(&fuera, p.join("no_seguir")).unwrap();
        assert_eq!(analizar(&p).unwrap().dock.estado, Estado::NoDetectado);
        fs::remove_dir_all(p).unwrap();
        fs::remove_dir_all(fuera).unwrap();
    }
}
