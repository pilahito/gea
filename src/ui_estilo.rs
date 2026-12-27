//! Motor CSS dinámico «Vortex Glass» + Modo Camaleón para Gea (GTK4 válido).
//! - Sin propiedades web incompatibles con GTK4 (`backdrop-filter`, `display: flex`, `gap`, `::before`).
//! - Recarga en vivo el `CssProvider` sin reiniciar la ventana.

use gea::fondos;
use gtk4::CssProvider;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemaVortex {
    pub accent_primary: String,
    pub accent_secondary: String,
    pub bg_glass: String,
    pub card_glass: String,
    pub text_main: String,
    pub text_muted: String,
}

impl TemaVortex {
    /// Paleta oficial «Vortex Glass» por defecto.
    pub fn vortex_defecto() -> Self {
        Self::con_acentos("#A855F7", "#2DD4BF")
    }

    /// Variante Vortex Glass con par de acentos personalizado.
    pub fn con_acentos(accent_primary: &str, accent_secondary: &str) -> Self {
        Self {
            accent_primary: accent_primary.into(),
            accent_secondary: accent_secondary.into(),
            bg_glass: "rgba(10, 14, 24, 0.74)".into(),
            card_glass: "rgba(20, 27, 45, 0.62)".into(),
            text_main: "#F1F5F9".into(),
            text_muted: "#94A3B8".into(),
        }
    }

    /// Deriva una variante «Modo Camaleón» legible desde 3 colores RGB (fondo, panel, acento).
    pub fn camaleon_desde_rgb(fondo: [u8; 3], panel: [u8; 3], acento: [u8; 3]) -> Self {
        // Mezcla un acento secundario complementario suave para degradados y glow.
        let sec = [
            acento[0].saturating_add(36).min(245),
            acento[1].saturating_add(18).min(245),
            acento[2].saturating_add(28).min(245),
        ];
        Self {
            accent_primary: fondos::rgb_a_hex(acento),
            accent_secondary: fondos::rgb_a_hex(sec),
            bg_glass: format!("rgba({}, {}, {}, 0.78)", fondo[0], fondo[1], fondo[2]),
            card_glass: format!("rgba({}, {}, {}, 0.68)", panel[0], panel[1], panel[2]),
            text_main: "#F1F5F9".into(),
            text_muted: "#94A3B8".into(),
        }
    }

    /// Construye el Modo Camaleón a partir de la paleta activa de Gea / Vitreus.
    pub fn camaleon_actual() -> Self {
        let pal = fondos::paleta_actual_gea();
        Self::camaleon_desde_rgb(pal[0], pal[1], pal[2])
    }
}

/// Genera la hoja de estilos GTK4 completa con `@define-color` dinámicos.
pub fn construir_css_vortex(tema: &TemaVortex) -> String {
    format!(
        r#"@define-color accent_primary {p};
@define-color accent_secondary {s};
@define-color bg_glass {bg};
@define-color card_glass {card};
@define-color text_main {tm};
@define-color text_muted {mu};

window.gea-vortex {{
  background-color: @bg_glass;
  color: @text_main;
}}

headerbar.gea-header {{
  background-color: rgba(10, 14, 24, 0.48);
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  box-shadow: none;
  padding: 6px 12px;
}}

.gea-sidebar {{
  background-color: rgba(12, 17, 30, 0.56);
  border-right: 1px solid rgba(255, 255, 255, 0.07);
  padding: 12px 10px;
}}

button.gea-nav-btn {{
  background: transparent;
  border: 1px solid transparent;
  border-radius: 12px;
  padding: 10px 14px;
  color: @text_muted;
  transition: background-color 180ms ease, border-color 180ms ease, box-shadow 180ms ease, color 180ms ease;
}}

button.gea-nav-btn:hover {{
  background-color: rgba(255, 255, 255, 0.06);
  color: @text_main;
}}

button.gea-nav-btn.active {{
  color: #FFFFFF;
  background-image: linear-gradient(135deg, alpha(@accent_primary, 0.30), alpha(@accent_secondary, 0.16));
  border: 1px solid alpha(@accent_primary, 0.70);
  box-shadow: 0 0 16px alpha(@accent_primary, 0.28);
}}

.gea-panel {{
  background-color: @card_glass;
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 16px;
  padding: 16px;
}}

.gea-wall-card {{
  background-color: @card_glass;
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: 14px;
  padding: 8px;
  transition: border-color 180ms ease, box-shadow 180ms ease, background-color 180ms ease;
}}

.gea-wall-card:hover {{
  border-color: alpha(@accent_secondary, 0.78);
  box-shadow: 0 0 20px alpha(@accent_primary, 0.32);
}}

.gea-wall-card.active {{
  border: 1.5px solid @accent_secondary;
  box-shadow: 0 0 22px alpha(@accent_secondary, 0.42);
}}

.gea-badge {{
  background-color: rgba(10, 14, 24, 0.78);
  border: 1px solid alpha(@accent_secondary, 0.55);
  border-radius: 999px;
  padding: 2px 9px;
  font-size: 11px;
  font-weight: 700;
  color: @accent_secondary;
}}

button.gea-cta {{
  background-image: linear-gradient(135deg, @accent_primary, @accent_secondary);
  color: #080C16;
  font-weight: 700;
  border: none;
  border-radius: 10px;
  padding: 8px 16px;
  box-shadow: 0 0 16px alpha(@accent_primary, 0.38);
}}

button.gea-cta:hover {{
  box-shadow: 0 0 24px alpha(@accent_secondary, 0.55);
}}

scale.gea-slider trough {{
  min-height: 7px;
  border-radius: 999px;
  background-color: rgba(255, 255, 255, 0.12);
}}

scale.gea-slider highlight {{
  border-radius: 999px;
  background-image: linear-gradient(90deg, @accent_primary, @accent_secondary);
}}

scale.gea-slider slider {{
  min-width: 18px;
  min-height: 18px;
  border-radius: 999px;
  background-color: #FFFFFF;
  border: 2px solid @accent_secondary;
  box-shadow: 0 0 12px alpha(@accent_secondary, 0.85);
}}

window.gea-demo-pill {{
  background-color: rgba(10, 14, 24, 0.86);
  border: 1.5px solid alpha(@accent_primary, 0.78);
  border-radius: 999px;
  box-shadow: 0 12px 34px rgba(0, 0, 0, 0.58), 0 0 22px alpha(@accent_primary, 0.38);
}}

progressbar.gea-demo-bar trough {{
  min-height: 5px;
  border-radius: 999px;
  background-color: rgba(255, 255, 255, 0.12);
}}

progressbar.gea-demo-bar progress {{
  border-radius: 999px;
  background-image: linear-gradient(90deg, @accent_primary, @accent_secondary);
}}

button.gea-accent-dot {{
  min-width: 18px;
  min-height: 18px;
  padding: 0;
  border-radius: 999px;
  border: 1px solid rgba(255, 255, 255, 0.35);
}}
button.gea-accent-vortex {{ background-image: linear-gradient(135deg, #A855F7, #2DD4BF); }}
button.gea-accent-matrix {{ background-image: linear-gradient(135deg, #00FF66, #00D1FF); }}
button.gea-accent-rosepine {{ background-image: linear-gradient(135deg, #EB6F92, #C4A7E7); }}
button.gea-accent-neon {{ background-image: linear-gradient(135deg, #FF2A5F, #FFB020); }}

dialog,
window.gea-modal {{
  background-color: @bg_glass;
  color: @text_main;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 14px;
}}

dialog headerbar,
window.gea-modal headerbar,
headerbar.gea-modal-header {{
  background-color: rgba(12, 17, 30, 0.90);
  border-bottom: 1px solid rgba(255, 255, 255, 0.10);
  box-shadow: none;
  padding: 6px 10px;
  min-height: 40px;
}}

windowcontrols {{
  margin: 0;
  padding: 0;
}}

windowcontrols > button {{
  min-width: 26px;
  min-height: 26px;
  padding: 0;
  margin: 0 2px;
  border-radius: 999px;
  background-color: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.10);
  color: @text_main;
}}

windowcontrols > button:hover {{
  background-color: alpha(@accent_primary, 0.28);
  border-color: alpha(@accent_primary, 0.65);
}}

windowcontrols > button.close:hover {{
  background-color: #F85149;
  border-color: #F85149;
  color: #080C16;
}}
"#,
        p = tema.accent_primary,
        s = tema.accent_secondary,
        bg = tema.bg_glass,
        card = tema.card_glass,
        tm = tema.text_main,
        mu = tema.text_muted
    )
}

/// Crea y registra un `CssProvider` en el display activo con Vortex Glass por defecto.
pub fn crear_proveedor_vortex() -> CssProvider {
    let proveedor = CssProvider::new();
    aplicar_css_vortex(&proveedor, &TemaVortex::vortex_defecto());
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &proveedor,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    proveedor
}

/// Recarga en vivo el tema sobre el `CssProvider` sin reiniciar Gea.
pub fn aplicar_css_vortex(proveedor: &CssProvider, tema: &TemaVortex) {
    let css = construir_css_vortex(tema);
    proveedor.load_from_data(&css);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn css_vortex_es_valido_para_gtk4_y_dinamico() {
        let def = TemaVortex::vortex_defecto();
        let css = construir_css_vortex(&def);
        assert!(css.contains("@define-color accent_primary #A855F7;"));
        assert!(css.contains("@define-color accent_secondary #2DD4BF;"));
        assert!(css.contains("window.gea-vortex"));
        assert!(css.contains("window.gea-demo-pill"));
        assert!(css.contains("window.gea-modal"));
        assert!(css.contains("windowcontrols > button"));
        for prohibido in ["backdrop-filter", "display: flex", "gap:", "::before"] {
            assert!(
                !css.contains(prohibido),
                "Propiedad web incompatible con GTK4 detectada: {prohibido}"
            );
        }

        let cam = TemaVortex::camaleon_desde_rgb([18, 24, 38], [28, 36, 54], [88, 166, 255]);
        let css_cam = construir_css_vortex(&cam);
        assert!(css_cam.contains("@define-color accent_primary #58A6FF;"));
        assert!(css_cam.contains("rgba(18, 24, 38, 0.78)"));
    }
}
