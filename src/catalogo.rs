//! Catálogo de shells completos de la comunidad (barra, paneles, lanzador, bloqueo…).
//!
//! Un shell completo no es un tema: trae su propio instalador, paquetes y servicios. Gea no lo
//! instala copiando carpetas ni ejecuta `sudo`: te dice si funciona en tu compositor, si tienes su
//! motor y qué comando oficial usar, para que lo ejecutes tú con tu contraseña.
//!
//! Cada ficha se ha comprobado leyendo el README y el instalador del propio proyecto
//! (diciembre de 2026). Si un proyecto cambia, hay que revisar su ficha.

use crate::motor;

pub struct Shell {
    pub id: &'static str,
    pub nombre: &'static str,
    pub repo: &'static str,
    pub motor: &'static str,
    /// Compositores que el proyecto dice soportar. Vacío = cualquiera de Wayland.
    pub compositores: &'static [&'static str],
    /// Comando oficial de instalación, tal como lo da el proyecto.
    pub instalar: &'static str,
    /// Modo de prueba o simulación oficial, si existe.
    pub probar: Option<&'static str>,
    /// Cómo se quita, si el proyecto lo indica.
    pub quitar: Option<&'static str>,
    /// El instalador pide contraseña (paquetes del sistema).
    pub pide_contrasena: bool,
    /// Novedades o avisos sobre la versión comprobada. Vacío = sin notas.
    pub notas: &'static str,
}

pub const SHELLS: &[Shell] = &[
    Shell {
        id: "vitreus",
        nombre: "Vitreus",
        repo: "natepayn3/Vitreus",
        motor: "pleamar",
        compositores: &["Hyprland", "Niri", "pleamar-wm", "Umbriel"],
        instalar: "curl -fsSL https://raw.githubusercontent.com/natepayn3/Vitreus/main/install.sh | sh",
        probar: Some("sh install.sh --dry-run   (o --test para probarlo junto a tu shell actual)"),
        quitar: Some("sh install.sh --uninstall"),
        pide_contrasena: true,
        notas: "",
    },
    Shell {
        id: "end4",
        nombre: "illogical-impulse (end-4)",
        repo: "end-4/dots-hyprland",
        motor: "Quickshell",
        compositores: &["Hyprland"],
        instalar: "git clone https://github.com/end-4/dots-hyprland && cd dots-hyprland && ./setup install",
        probar: None,
        quitar: Some("./setup uninstall"),
        pide_contrasena: true,
        notas: "",
    },
    Shell {
        id: "caelestia",
        nombre: "Caelestia",
        repo: "caelestia-dots/shell",
        motor: "Quickshell",
        compositores: &["Hyprland"],
        instalar: "paru -S caelestia-shell   (Arch, desde AUR)",
        probar: Some("nix run github:caelestia-dots/shell#with-cli   (solo con Nix)"),
        quitar: Some("paru -R caelestia-shell"),
        pide_contrasena: true,
        notas: "",
    },
    Shell {
        id: "dms",
        nombre: "Dux Modular Shell (DMS)",
        repo: "duxlabs-dev/dux-shell",
        motor: "Quickshell",
        compositores: &["Niri", "Hyprland", "MangoWC", "Sway", "labwc", "Scroll", "Miracle WM"],
        instalar: "curl -fsSL https://install.duxlabs.dev | sh",
        probar: None,
        quitar: None,
        pide_contrasena: true,
        notas: "Versión 1.6 «Marble Tabby», publicada el 3 de septiembre de 2026 (el anuncio la llama DankMaterialShell). Trae la barra Dank Island, un IPC unas 5 veces más rápido, dms backup create y restore, y un navegador de plugins en cuadrícula. El anuncio no da un comando de instalación estándar: verifica el de arriba antes de usarlo.",
    },
    Shell {
        id: "serpantinum",
        nombre: "Serpantinum",
        repo: "ilyamiro/serpantinum",
        motor: "Quickshell",
        compositores: &["Hyprland", "Niri", "Sway", "Mango", "Umbriel"],
        instalar: "curl -fsSL https://install.serpantinum.dev | bash",
        probar: None,
        quitar: Some("serpantinum update rollback   (vuelve a la versión anterior)"),
        pide_contrasena: true,
        notas: "",
    },
];

/// Compositor en el que corre la sesión, por las variables que cada uno deja.
pub fn compositor_actual() -> Option<&'static str> {
    let hay = |v: &str| std::env::var_os(v).is_some_and(|x| !x.is_empty());
    if hay("HYPRLAND_INSTANCE_SIGNATURE") {
        return Some("Hyprland");
    }
    if hay("NIRI_SOCKET") {
        return Some("Niri");
    }
    if hay("SWAYSOCK") {
        return Some("Sway");
    }
    let escritorio = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    SHELLS
        .iter()
        .flat_map(|s| s.compositores.iter())
        .find(|c| escritorio.split(':').any(|e| e.eq_ignore_ascii_case(c)))
        .copied()
}

/// ¿Funciona este shell en ese compositor? Sin compositor conocido, se muestra todo.
pub fn compatible(s: &Shell, compositor: Option<&str>) -> bool {
    match compositor {
        None => true,
        Some(c) => s.compositores.is_empty() || s.compositores.iter().any(|x| x.eq_ignore_ascii_case(c)),
    }
}

pub fn buscar(id: &str) -> Option<&'static Shell> {
    SHELLS.iter().find(|s| s.id == id)
}

/// ¿Está instalado el motor que necesita?
pub fn motor_listo(s: &Shell) -> bool {
    motor::motor_instalado(s.motor)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_shell_usa_un_motor_que_gea_conoce() {
        for s in SHELLS {
            assert!(motor::MOTORES.iter().any(|m| m.nombre == s.motor), "{} usa un motor desconocido", s.id);
        }
    }

    #[test]
    fn los_ids_no_se_repiten() {
        for (i, s) in SHELLS.iter().enumerate() {
            assert!(SHELLS[i + 1..].iter().all(|o| o.id != s.id), "id repetido: {}", s.id);
        }
    }

    #[test]
    fn filtra_por_compositor() {
        let en_sway: Vec<_> = SHELLS.iter().filter(|s| compatible(s, Some("Sway"))).map(|s| s.id).collect();
        assert!(en_sway.contains(&"dms") && en_sway.contains(&"serpantinum"));
        assert!(!en_sway.contains(&"end4") && !en_sway.contains(&"caelestia"));
        assert_eq!(SHELLS.iter().filter(|s| compatible(s, None)).count(), SHELLS.len());
    }
}
