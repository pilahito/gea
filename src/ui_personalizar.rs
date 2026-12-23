//! Pestaña GTK4 «Personalizar»: combina la apariencia de Gea (paletas/temas) con los ajustes
//! visuales reversibles de `gea::personalizacion` (gaps, borde, redondeo, opacidad, blur,
//! animaciones y colores sincronizados compositor/GTK/Kitty).

use gea::personalizacion::{self, AjustesVisuales, ColoresSincronizados};
use gtk4::{
    prelude::*, Adjustment, Box as GBox, Button, Entry, Label, Orientation, ScrolledWindow,
    SpinButton, Stack, StackSwitcher, Switch,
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
