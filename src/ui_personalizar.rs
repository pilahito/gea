//! Pestaña GTK4 «Personalizar»: combina la apariencia de Gea (paletas/temas) con los ajustes
//! visuales reversibles de `gea::personalizacion` (gaps, borde, redondeo, opacidad, blur,
//! animaciones y colores sincronizados compositor/GTK/Kitty).

use gea::personalizacion::{self, AjustesVisuales, ColoresSincronizados, ProgramacionDiaNoche};
use gtk4::{
    prelude::*, Adjustment, Box as GBox, Button, DropDown, Entry, Label, Orientation,
    ScrolledWindow, SpinButton, Stack, StackSwitcher, Switch,
};
use std::path::PathBuf;

fn etiqueta(s: &str) -> Label {
    Label::builder().label(s).xalign(0.0).wrap(true).build()
}

fn dir_config_usuario() -> Result<PathBuf, String> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty() && std::path::Path::new(v).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| "No se pudo determinar ~/.config".into())
}

fn fila_spin(
    titulo: &str,
    inicial: f64,
    min: f64,
    max: f64,
    paso: f64,
    digitos: u32,
) -> (GBox, SpinButton) {
    let fila = GBox::new(Orientation::Horizontal, 12);
    let lbl = etiqueta(titulo);
    lbl.set_hexpand(true);
    let adj = Adjustment::new(inicial, min, max, paso, paso * 2.0, 0.0);
    let spin = SpinButton::new(Some(&adj), paso, digitos);
    spin.set_valign(gtk4::Align::Center);
    fila.append(&lbl);
    fila.append(&spin);
    (fila, spin)
}

fn fila_switch(titulo: &str, activo: bool) -> (GBox, Switch) {
    let fila = GBox::new(Orientation::Horizontal, 12);
    let lbl = etiqueta(titulo);
    lbl.set_hexpand(true);
    let sw = Switch::new();
    sw.set_active(activo);
    sw.set_valign(gtk4::Align::Center);
    fila.append(&lbl);
    fila.append(&sw);
    (fila, sw)
}

fn fila_color(titulo: &str, valor: &str) -> (GBox, Entry) {
    let fila = GBox::new(Orientation::Horizontal, 12);
    let lbl = etiqueta(titulo);
    lbl.set_hexpand(true);
    let entry = Entry::builder()
        .placeholder_text("#RRGGBB")
        .text(valor)
        .width_chars(10)
        .build();
    fila.append(&lbl);
    fila.append(&entry);
    (fila, entry)
}

fn color_opcional(entry: &Entry) -> Option<String> {
    let t = entry.text().trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn panel_ajustes_visuales() -> GBox {
    let p = GBox::new(Orientation::Vertical, 14);
    p.set_margin_top(16);
    p.set_margin_bottom(18);
    p.set_margin_start(24);
    p.set_margin_end(24);

    let h = etiqueta("Ajustes visuales reversibles");
    h.add_css_class("gea-page-title");
    p.append(&h);
    p.append(&etiqueta(
        "Se guardan en ~/.config/gea/personalizacion/ y se inyectan siempre antes del bloque de hardware, sin tocar los archivos originales del autor.",
    ));

    let dir_pers = personalizacion::dir_personalizacion();
    let actual = personalizacion::cargar_ajustes(&dir_pers).unwrap_or_default();

    let tarjeta_geom = GBox::new(Orientation::Vertical, 10);
    tarjeta_geom.add_css_class("gea-card");
    let t_geom = etiqueta("Ventanas y efectos");
    t_geom.add_css_class("gea-card-title");
    tarjeta_geom.append(&t_geom);

    let (f, gaps_in) = fila_spin(
        "Espacio interior (gaps_in)",
        actual.gaps_in.unwrap_or(6) as f64,
        0.0,
        64.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, gaps_out) = fila_spin(
        "Espacio exterior (gaps_out)",
        actual.gaps_out.unwrap_or(12) as f64,
        0.0,
        96.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, borde) = fila_spin(
        "Grosor de borde",
        actual.borde.unwrap_or(2) as f64,
        0.0,
        16.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, redondeo) = fila_spin(
        "Redondeo de esquinas",
        actual.redondeo.unwrap_or(8) as f64,
        0.0,
        32.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, op_act) = fila_spin(
        "Opacidad activa",
        actual.opacidad_activa.unwrap_or(1.0) as f64,
        0.1,
        1.0,
        0.05,
        2,
    );
    tarjeta_geom.append(&f);
    let (f, op_inact) = fila_spin(
        "Opacidad inactiva",
        actual.opacidad_inactiva.unwrap_or(0.95) as f64,
        0.1,
        1.0,
        0.05,
        2,
    );
    tarjeta_geom.append(&f);
    let (f, blur) = fila_switch("Desenfoque (blur)", actual.blur.unwrap_or(true));
    tarjeta_geom.append(&f);
    let (f, anim) = fila_switch("Animaciones", actual.animaciones.unwrap_or(true));
    tarjeta_geom.append(&f);
    p.append(&tarjeta_geom);

    let tarjeta_col = GBox::new(Orientation::Vertical, 10);
    tarjeta_col.add_css_class("gea-card");
    let t_col = etiqueta("Colores sincronizados (compositor / GTK / Kitty)");
    t_col.add_css_class("gea-card-title");
    tarjeta_col.append(&t_col);
    let col_act = actual.colores.as_ref();
    let (f, c_fondo) = fila_color("Fondo (#RRGGBB)", col_act.map_or("", |c| c.fondo.as_str()));
    tarjeta_col.append(&f);
    let (f, c_texto) = fila_color("Texto (#RRGGBB)", col_act.map_or("", |c| c.texto.as_str()));
    tarjeta_col.append(&f);
    let (f, c_acento) = fila_color(
        "Acento (#RRGGBB)",
        col_act.map_or("", |c| c.acento.as_str()),
    );
    tarjeta_col.append(&f);
    let (f, c_bact) = fila_color(
        "Borde activo (opcional)",
        col_act
            .and_then(|c| c.borde_activo.as_deref())
            .unwrap_or(""),
    );
    tarjeta_col.append(&f);
    let (f, c_binact) = fila_color(
        "Borde inactivo (opcional)",
        col_act
            .and_then(|c| c.borde_inactivo.as_deref())
            .unwrap_or(""),
    );
    tarjeta_col.append(&f);
    p.append(&tarjeta_col);

    // Alternancia Día / Noche automática
    let dn_act = actual.dia_noche.clone().unwrap_or_default();
    let tarjeta_dn = GBox::new(Orientation::Vertical, 10);
    tarjeta_dn.add_css_class("gea-card");
    let t_dn = etiqueta("Alternancia Día / Noche automática");
    t_dn.add_css_class("gea-card-title");
    tarjeta_dn.append(&t_dn);
    let (f, dn_activo) = fila_switch("Activar cambio por franja horaria", dn_act.activo);
    tarjeta_dn.append(&f);
    let (f, dn_hora_dia) = fila_spin(
        "Inicio del día (hora 0–23)",
        dn_act.hora_dia as f64,
        0.0,
        23.0,
        1.0,
        0,
    );
    tarjeta_dn.append(&f);
    let (f, dn_hora_noche) = fila_spin(
        "Inicio de la noche (hora 0–23)",
        dn_act.hora_noche as f64,
        0.0,
        23.0,
        1.0,
        0,
    );
    tarjeta_dn.append(&f);
    let (f, dn_estilo_dia) = fila_color("Paleta / estilo de día", &dn_act.estilo_dia);
    tarjeta_dn.append(&f);
    let (f, dn_estilo_noche) = fila_color("Paleta / estilo de noche", &dn_act.estilo_noche);
    tarjeta_dn.append(&f);
    let nota_dn = etiqueta("Si hay un juego abierto, el cambio se pospone automáticamente.");
    nota_dn.add_css_class("dim-label");
    tarjeta_dn.append(&nota_dn);
    p.append(&tarjeta_dn);

    // Escala y monitor objetivo para barras, shells y docks
    let tarjeta_capas = GBox::new(Orientation::Vertical, 10);
    tarjeta_capas.add_css_class("gea-card");
    let t_capas = etiqueta("Barras, shells y docks (escala y monitor)");
    t_capas.add_css_class("gea-card-title");
    tarjeta_capas.append(&t_capas);

    let fila_esc = GBox::new(Orientation::Horizontal, 12);
    let lbl_esc = etiqueta("Escala preferida");
    lbl_esc.set_hexpand(true);
    let dd_escala = DropDown::from_strings(&["Automática", "75%", "100%", "125%", "150%"]);
    dd_escala.set_selected(match actual.escala_ui {
        Some(75) => 1,
        Some(100) => 2,
        Some(125) => 3,
        Some(150) => 4,
        _ => 0,
    });
    fila_esc.append(&lbl_esc);
    fila_esc.append(&dd_escala);
    tarjeta_capas.append(&fila_esc);

    let fila_mon = GBox::new(Orientation::Horizontal, 12);
    let lbl_mon = etiqueta("Monitor preferido");
    lbl_mon.set_hexpand(true);
    let dd_monitor =
        DropDown::from_strings(&["Automático", "Principal", "Secundario", "Personalizado"]);
    let mon_txt = actual.monitor_preferido.as_deref().unwrap_or("");
    let (mon_idx, mon_custom) = match mon_txt {
        "" => (0, ""),
        "principal" => (1, ""),
        "secundario" => (2, ""),
        otro => (3, otro),
    };
    dd_monitor.set_selected(mon_idx);
    fila_mon.append(&lbl_mon);
    fila_mon.append(&dd_monitor);
    tarjeta_capas.append(&fila_mon);

    let (f, entry_mon) = fila_color("Nombre de salida (ej. HDMI-A-1, DP-1)", mon_custom);
    entry_mon.set_placeholder_text(Some("HDMI-A-1 / DP-1"));
    tarjeta_capas.append(&f);
    let nota_hw = etiqueta("Estas preferencias se aplican a las capas gestionadas por Gea sin modificar el bloque GEA HARDWARE.");
    nota_hw.add_css_class("dim-label");
    tarjeta_capas.append(&nota_hw);
    p.append(&tarjeta_capas);

    let acciones = GBox::new(Orientation::Horizontal, 8);
    let aplicar = Button::with_label("Guardar y aplicar");
    aplicar.add_css_class("suggested-action");
    let restablecer = Button::with_label("Restablecer al estilo del autor");
    acciones.append(&aplicar);
    acciones.append(&restablecer);
    p.append(&acciones);

    let estado = etiqueta("Los cambios solo modifican el bloque delimitado de Gea.");
    estado.add_css_class("dim-label");
    p.append(&estado);

    let est = estado.clone();
    aplicar.connect_clicked(move |_| {
        let fondo = color_opcional(&c_fondo);
        let texto = color_opcional(&c_texto);
        let acento = color_opcional(&c_acento);
        let colores = match (fondo, texto, acento) {
            (Some(fondo), Some(texto), Some(acento)) => Some(ColoresSincronizados {
                fondo,
                texto,
                acento,
                borde_activo: color_opcional(&c_bact),
                borde_inactivo: color_opcional(&c_binact),
            }),
            (None, None, None) => None,
            _ => {
                est.set_label("Para sincronizar colores completa fondo, texto y acento (#RRGGBB).");
                return;
            }
        };

        let escala_ui = match dd_escala.selected() {
            1 => Some(75),
            2 => Some(100),
            3 => Some(125),
            4 => Some(150),
            _ => None,
        };
        let monitor_preferido = match dd_monitor.selected() {
            1 => Some("principal".to_string()),
            2 => Some("secundario".to_string()),
            3 => {
                let s = entry_mon.text().trim().to_string();
                (!s.is_empty()).then_some(s)
            }
            _ => None,
        };
        let dia_noche = Some(ProgramacionDiaNoche {
            activo: dn_activo.is_active(),
            hora_dia: dn_hora_dia.value().round() as u8,
            hora_noche: dn_hora_noche.value().round() as u8,
            estilo_dia: {
                let t = dn_estilo_dia.text().trim().to_string();
                if t.is_empty() {
                    "claro".into()
                } else {
                    t
                }
            },
            estilo_noche: {
                let t = dn_estilo_noche.text().trim().to_string();
                if t.is_empty() {
                    "oscuro".into()
                } else {
                    t
                }
            },
            colores_dia: None,
            colores_noche: None,
        });

        let ajustes = AjustesVisuales {
            gaps_in: Some(gaps_in.value().round() as u16),
            gaps_out: Some(gaps_out.value().round() as u16),
            borde: Some(borde.value().round() as u16),
            redondeo: Some(redondeo.value().round() as u16),
            opacidad_activa: Some(op_act.value() as f32),
            opacidad_inactiva: Some(op_inact.value() as f32),
            blur: Some(blur.is_active()),
            animaciones: Some(anim.is_active()),
            colores,
            dia_noche,
            escala_ui,
            monitor_preferido,
        };

        let res = dir_config_usuario().and_then(|cfg| {
            personalizacion::guardar_ajustes(&personalizacion::dir_personalizacion(), &ajustes)?;
            personalizacion::aplicar_personalizacion(&cfg, &ajustes)
        });
        match res {
            Ok(r) => est.set_label(&format!(
                "Personalización guardada y aplicada ({} archivos actualizados).",
                r.archivos_modificados.len()
            )),
            Err(e) => est.set_label(&format!("No se pudo aplicar: {e}")),
        }
    });

    restablecer.connect_clicked(move |_| {
        let res = dir_config_usuario().and_then(|cfg| {
            personalizacion::restablecer_personalizacion(
                &cfg,
                &personalizacion::dir_personalizacion(),
            )
        });
        match res {
            Ok(r) => estado.set_label(&format!(
                "Restablecido al estilo del autor ({} archivos limpiados). El bloque de hardware no se tocó.",
                r.archivos_modificados.len()
            )),
            Err(e) => estado.set_label(&format!("No se pudo restablecer: {e}")),
        }
    });

    p
}

/// Construye la pestaña «Personalizar» agrupando Paletas/Apariencia y Ajustes visuales.
pub fn crear(apariencia: GBox) -> GBox {
    let raiz = GBox::new(Orientation::Vertical, 10);
    raiz.set_margin_top(12);
    let sub = Stack::new();
    sub.set_vexpand(true);
    sub.set_hexpand(true);
    let switcher = StackSwitcher::new();
    switcher.set_stack(Some(&sub));
    switcher.set_halign(gtk4::Align::Start);
    switcher.set_margin_start(24);
    switcher.set_margin_end(24);

    let scroll_ajustes = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .vexpand(true)
        .child(&panel_ajustes_visuales())
        .build();

    sub.add_titled(&apariencia, Some("colores"), "Colores y tema");
    sub.add_titled(&scroll_ajustes, Some("compositor"), "Ajustes visuales");

    raiz.append(&switcher);
    raiz.append(&sub);
    raiz
}
