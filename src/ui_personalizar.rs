//! Pestaña GTK4 «Personalizar»: combina la apariencia de Gea (paletas/temas) con los ajustes
//! visuales reversibles de `gea::personalizacion` (gaps, borde, redondeo, opacidad, blur,
//! animaciones y colores sincronizados compositor/GTK/Kitty).

use gea::personalizacion::{self, AjustesVisuales, ColoresSincronizados, ProgramacionDiaNoche};
use gtk4::{
    prelude::*, Adjustment, Box as GBox, Button, DropDown, Entry, Label, Orientation,
    ScrolledWindow, SpinButton, Stack, Switch,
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

    let h = etiqueta(gea::idioma::tr("cust.titulo"));
    h.add_css_class("gea-page-title");
    p.append(&h);
    p.append(&etiqueta(gea::idioma::tr("cust.subtitulo")));

    let dir_pers = personalizacion::dir_personalizacion();
    let actual = personalizacion::cargar_ajustes(&dir_pers).unwrap_or_default();

    let tarjeta_geom = GBox::new(Orientation::Vertical, 10);
    tarjeta_geom.add_css_class("gea-card");
    let t_geom = etiqueta(gea::idioma::tr("cust.ventanas_efectos"));
    t_geom.add_css_class("gea-card-title");
    tarjeta_geom.append(&t_geom);

    let (f, gaps_in) = fila_spin(
        gea::idioma::tr("cust.gaps_in"),
        actual.gaps_in.unwrap_or(6) as f64,
        0.0,
        64.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, gaps_out) = fila_spin(
        gea::idioma::tr("cust.gaps_out"),
        actual.gaps_out.unwrap_or(12) as f64,
        0.0,
        96.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, borde) = fila_spin(
        gea::idioma::tr("cust.borde"),
        actual.borde.unwrap_or(2) as f64,
        0.0,
        16.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, redondeo) = fila_spin(
        gea::idioma::tr("cust.redondeo"),
        actual.redondeo.unwrap_or(8) as f64,
        0.0,
        32.0,
        1.0,
        0,
    );
    tarjeta_geom.append(&f);
    let (f, op_act) = fila_spin(
        gea::idioma::tr("cust.op_act"),
        actual.opacidad_activa.unwrap_or(1.0) as f64,
        0.1,
        1.0,
        0.05,
        2,
    );
    tarjeta_geom.append(&f);
    let (f, op_inact) = fila_spin(
        gea::idioma::tr("cust.op_inact"),
        actual.opacidad_inactiva.unwrap_or(0.95) as f64,
        0.1,
        1.0,
        0.05,
        2,
    );
    tarjeta_geom.append(&f);
    let (f, blur) = fila_switch(gea::idioma::tr("cust.blur"), actual.blur.unwrap_or(true));
    tarjeta_geom.append(&f);
    let (f, anim) = fila_switch(
        gea::idioma::tr("cust.anim"),
        actual.animaciones.unwrap_or(true),
    );
    tarjeta_geom.append(&f);
    p.append(&tarjeta_geom);

    let tarjeta_col = GBox::new(Orientation::Vertical, 10);
    tarjeta_col.add_css_class("gea-card");
    let t_col = etiqueta(gea::idioma::tr("cust.colores_sinc"));
    t_col.add_css_class("gea-card-title");
    tarjeta_col.append(&t_col);
    let col_act = actual.colores.as_ref();
    let (f, c_fondo) = fila_color(
        gea::idioma::tr("cust.c_fondo"),
        col_act.map_or("", |c| c.fondo.as_str()),
    );
    tarjeta_col.append(&f);
    let (f, c_texto) = fila_color(
        gea::idioma::tr("cust.c_texto"),
        col_act.map_or("", |c| c.texto.as_str()),
    );
    tarjeta_col.append(&f);
    let (f, c_acento) = fila_color(
        gea::idioma::tr("cust.c_acento"),
        col_act.map_or("", |c| c.acento.as_str()),
    );
    tarjeta_col.append(&f);
    let (f, c_bact) = fila_color(
        gea::idioma::tr("cust.c_bact"),
        col_act
            .and_then(|c| c.borde_activo.as_deref())
            .unwrap_or(""),
    );
    tarjeta_col.append(&f);
    let (f, c_binact) = fila_color(
        gea::idioma::tr("cust.c_binact"),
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
    let t_dn = etiqueta(gea::idioma::tr("cust.dia_noche"));
    t_dn.add_css_class("gea-card-title");
    tarjeta_dn.append(&t_dn);
    let (f, dn_activo) = fila_switch(gea::idioma::tr("cust.dn_activo"), dn_act.activo);
    tarjeta_dn.append(&f);
    let (f, dn_hora_dia) = fila_spin(
        gea::idioma::tr("cust.dn_dia"),
        dn_act.hora_dia as f64,
        0.0,
        23.0,
        1.0,
        0,
    );
    tarjeta_dn.append(&f);
    let (f, dn_hora_noche) = fila_spin(
        gea::idioma::tr("cust.dn_noche"),
        dn_act.hora_noche as f64,
        0.0,
        23.0,
        1.0,
        0,
    );
    tarjeta_dn.append(&f);
    let (f, dn_estilo_dia) = fila_color(gea::idioma::tr("cust.dn_estilo_dia"), &dn_act.estilo_dia);
    tarjeta_dn.append(&f);
    let (f, dn_estilo_noche) = fila_color(
        gea::idioma::tr("cust.dn_estilo_noche"),
        &dn_act.estilo_noche,
    );
    tarjeta_dn.append(&f);
    let nota_dn = etiqueta(gea::idioma::tr("cust.dn_nota"));
    nota_dn.add_css_class("dim-label");
    tarjeta_dn.append(&nota_dn);
    p.append(&tarjeta_dn);

    // Escala y monitor objetivo para barras, shells y docks
    let tarjeta_capas = GBox::new(Orientation::Vertical, 10);
    tarjeta_capas.add_css_class("gea-card");
    let t_capas = etiqueta(gea::idioma::tr("cust.escala_monitor"));
    t_capas.add_css_class("gea-card-title");
    tarjeta_capas.append(&t_capas);

    let fila_esc = GBox::new(Orientation::Horizontal, 12);
    let lbl_esc = etiqueta(gea::idioma::tr("cust.escala"));
    lbl_esc.set_hexpand(true);
    let dd_escala = DropDown::from_strings(&[
        gea::idioma::tr("cust.escala_auto"),
        "75%",
        "100%",
        "125%",
        "150%",
    ]);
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
    let lbl_mon = etiqueta(gea::idioma::tr("cust.monitor"));
    lbl_mon.set_hexpand(true);
    let dd_monitor = DropDown::from_strings(&[
        gea::idioma::tr("cust.mon_auto"),
        gea::idioma::tr("cust.mon_princ"),
        gea::idioma::tr("cust.mon_sec"),
        gea::idioma::tr("cust.mon_custom"),
    ]);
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

    let (f, entry_mon) = fila_color(gea::idioma::tr("cust.mon_salida"), mon_custom);
    entry_mon.set_placeholder_text(Some("HDMI-A-1 / DP-1"));
    tarjeta_capas.append(&f);
    let nota_hw = etiqueta(gea::idioma::tr("cust.mon_nota"));
    nota_hw.add_css_class("dim-label");
    tarjeta_capas.append(&nota_hw);
    p.append(&tarjeta_capas);

    let acciones = GBox::new(Orientation::Horizontal, 8);
    let aplicar = Button::with_label(gea::idioma::tr("cust.guardar_aplicar"));
    aplicar.add_css_class("suggested-action");
    let probar_vivo = Button::with_label(gea::idioma::tr("demo.probar_vivo"));
    let restablecer = Button::with_label(gea::idioma::tr("cust.restablecer"));
    acciones.append(&aplicar);
    acciones.append(&probar_vivo);
    acciones.append(&restablecer);
    p.append(&acciones);

    let estado = etiqueta(gea::idioma::tr("cust.estado_ini"));
    estado.add_css_class("dim-label");
    p.append(&estado);

    {
        let est_demo = estado.clone();
        let gi = gaps_in.clone();
        let go = gaps_out.clone();
        let bd = borde.clone();
        let rd = redondeo.clone();
        let oa = op_act.clone();
        let oi = op_inact.clone();
        let bl = blur.clone();
        let an = anim.clone();
        let btn_guardar_real = aplicar.clone();
        probar_vivo.connect_clicked(move |b| {
            let cmds = [
                format!("keyword general:gaps_in {}", gi.value().round() as u16),
                format!("keyword general:gaps_out {}", go.value().round() as u16),
                format!("keyword general:border_size {}", bd.value().round() as u16),
                format!("keyword decoration:rounding {}", rd.value().round() as u16),
                format!("keyword decoration:active_opacity {:.2}", oa.value()),
                format!("keyword decoration:inactive_opacity {:.2}", oi.value()),
                format!(
                    "keyword decoration:blur:enabled {}",
                    if bl.is_active() { "true" } else { "false" }
                ),
                format!(
                    "keyword animations:enabled {}",
                    if an.is_active() { "true" } else { "false" }
                ),
            ];
            let refs: Vec<&str> = cmds.iter().map(String::as_str).collect();
            match gea::preview::iniciar_demo_en_memoria(
                gea::idioma::tr("pers.tab_visuales"),
                &refs,
                Some(30),
            ) {
                Ok(demo) => {
                    let padre_w = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
                    let guardar_cb = btn_guardar_real.clone();
                    crate::ui_tienda::mostrar_control_demo_con_accion(
                        padre_w,
                        demo,
                        None,
                        Some(Box::new(move || {
                            guardar_cb.emit_clicked();
                        })),
                    );
                }
                Err(e) => est_demo.set_label(&e),
            }
        });
    }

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
                est.set_label(gea::idioma::tr("cust.estado_colores"));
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

    // Decoración de ventanas (`src/decoracion.rs`): botones `hyprbars` y dock con paleta del dotfile.
    let card_dec = GBox::new(Orientation::Vertical, 6);
    card_dec.add_css_class("gea-card");
    let t_dec = etiqueta(gea::idioma::dos(
        "Al aplicar un tema",
        "When applying a theme",
    ));
    t_dec.add_css_class("gea-card-title");
    card_dec.append(&t_dec);
    let dec_actual = gea::decoracion::cargar_ajustes(&gea::decoracion::ruta_ajustes());
    let cb_dec_botones = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Añadir botones de ventana (− □ ✕) con los colores del tema si no los trae",
        "Add window buttons (− □ ✕) in the theme colors if it has none",
    ));
    cb_dec_botones.set_active(dec_actual.botones);
    let cb_dec_dock = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Añadir un dock con los colores del tema si no lo trae",
        "Add a dock in the theme colors if it has none",
    ));
    cb_dec_dock.set_active(dec_actual.dock);
    let cb_dec_pers = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Conservar lo mío: idioma, teclado, monitores y mis atajos",
        "Keep my own settings: language, keyboard, monitors and shortcuts",
    ));
    cb_dec_pers.set_active(dec_actual.personales);
    let est_dec = etiqueta(gea::idioma::dos(
        "Si el tema ya trae botones o dock, se respetan los suyos.",
        "If the theme already has buttons or a dock, its own are kept.",
    ));
    est_dec.add_css_class("gea-muted");
    let dec_rc = std::rc::Rc::new(std::cell::RefCell::new(dec_actual));
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_dec_botones.connect_toggled(move |cb| {
            d.borrow_mut().botones = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::tr("pers.dec_btn_ok")),
                Err(err) => e.set_label(&format!("Error al guardar decoración: {err}")),
            }
        });
    }
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_dec_dock.connect_toggled(move |cb| {
            d.borrow_mut().dock = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::tr("pers.dec_dock_ok")),
                Err(err) => e.set_label(&format!("Error al guardar decoración: {err}")),
            }
        });
    }
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_dec_pers.connect_toggled(move |cb| {
            d.borrow_mut().personales = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::dos(
                    "Preferencia guardada. Se usará al aplicar el próximo tema.",
                    "Preference saved. It will be used for the next theme.",
                )),
                Err(err) => e.set_label(&format!("Error al guardar decoración: {err}")),
            }
        });
    }
    let cb_esconder = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Esconder el dock hasta llevar el ratón al borde de abajo",
        "Hide the dock until the mouse reaches the bottom edge",
    ));
    cb_esconder.set_active(dec_rc.borrow().dock_esconder);
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_esconder.connect_toggled(move |cb| {
            d.borrow_mut().dock_esconder = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::dos(
                    "Preferencia guardada. Se usará al aplicar el próximo tema.",
                    "Preference saved. It will be used for the next theme.",
                )),
                Err(err) => e.set_label(&err),
            }
        });
    }
    let cb_fondo = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Cambiar también el fondo de pantalla si el tema trae uno",
        "Also change the wallpaper if the theme has one",
    ));
    cb_fondo.set_active(dec_rc.borrow().fondo_del_tema);
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_fondo.connect_toggled(move |cb| {
            d.borrow_mut().fondo_del_tema = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::dos(
                    "Preferencia guardada. Se usará al aplicar el próximo tema.",
                    "Preference saved. It will be used for the next theme.",
                )),
                Err(err) => e.set_label(&err),
            }
        });
    }
    let cb_captura = gtk4::CheckButton::with_label(gea::idioma::dos(
        "La misma captura de pantalla (tecla Impr) con todos los temas",
        "The same screenshot (Print key) with every theme",
    ));
    cb_captura.set_active(dec_rc.borrow().captura);
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_captura.connect_toggled(move |cb| {
            d.borrow_mut().captura = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::dos(
                    "Preferencia guardada. Se usará al aplicar el próximo tema.",
                    "Preference saved. It will be used for the next theme.",
                )),
                Err(err) => e.set_label(&err),
            }
        });
    }
    let cb_panel = gtk4::CheckButton::with_label(gea::idioma::dos(
        "SUPER + W abre los fondos y SUPER + coma el estilo, con todos los temas",
        "SUPER + W opens wallpapers and SUPER + comma the style, with every theme",
    ));
    cb_panel.set_active(dec_rc.borrow().panel);
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_panel.connect_toggled(move |cb| {
            d.borrow_mut().panel = cb.is_active();
            match gea::decoracion::guardar_ajustes(&gea::decoracion::ruta_ajustes(), &d.borrow()) {
                Ok(()) => e.set_label(gea::idioma::dos(
                    "Preferencia guardada. Se usará al aplicar el próximo tema.",
                    "Preference saved. It will be used for the next theme.",
                )),
                Err(err) => e.set_label(&err),
            }
        });
    }
    let btn_panel = Button::with_label(gea::idioma::dos(
        "Abrir el panel de fondos y estilo",
        "Open the wallpaper and style panel",
    ));
    {
        let e = est_dec.clone();
        btn_panel.connect_clicked(move |_| {
            if let Err(err) = gea::estilo::panel("estilo") {
                e.set_label(&err);
            }
        });
    }
    let cb_iconos = gtk4::CheckButton::with_label(gea::idioma::dos(
        "Mostrar mis iconos y carpetas en el escritorio",
        "Show my icons and folders on the desktop",
    ));
    cb_iconos.set_active(dec_rc.borrow().iconos_escritorio);
    {
        let d = dec_rc.clone();
        let e = est_dec.clone();
        cb_iconos.connect_toggled(move |cb| {
            let activo = cb.is_active();
            if d.borrow().iconos_escritorio == activo {
                return;
            }
            match gea::escritorio::activar(activo) {
                Ok(()) => {
                    d.borrow_mut().iconos_escritorio = activo;
                    e.set_label(gea::idioma::dos("Listo.", "Done."));
                }
                Err(err) => {
                    e.set_label(&err);
                    cb.set_active(!activo);
                }
            }
        });
    }
    let btn_quitar_dec = Button::with_label(gea::idioma::tr("pers.dec_quitar"));
    {
        let e = est_dec.clone();
        btn_quitar_dec.connect_clicked(move |_| {
            let res = dir_config_usuario().and_then(|cfg| {
                let datos = gea::rutas::dir_datos();
                let hypr = cfg.join("hypr");
                // Crea respaldo previo de hyprland.lua / hyprland.conf antes de quitar el bloque.
                let respaldo = datos.join("copias").join(format!(
                    "decoracion-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs()
                ));
                for f in ["hyprland.lua", "hyprland.conf"] {
                    let origen = hypr.join(f);
                    if origen.is_file() {
                        let _ = std::fs::create_dir_all(&respaldo);
                        let _ = std::fs::copy(&origen, respaldo.join(f));
                    }
                }
                gea::decoracion::quitar(&datos, &hypr)
            });
            match res {
                Ok(()) => e.set_label(gea::idioma::tr("pers.dec_quitado")),
                Err(err) => e.set_label(&format!("No se pudo quitar: {err}")),
            }
        });
    }
    card_dec.append(&cb_dec_pers);
    card_dec.append(&cb_esconder);
    card_dec.append(&cb_fondo);
    card_dec.append(&cb_captura);
    card_dec.append(&cb_panel);
    card_dec.append(&btn_panel);
    card_dec.append(&cb_iconos);
    card_dec.append(&cb_dec_botones);
    card_dec.append(&cb_dec_dock);
    card_dec.append(&btn_quitar_dec);
    card_dec.append(&est_dec);
    p.append(&card_dec);

    p
}

fn envolver_scroll(contenido: GBox) -> ScrolledWindow {
    ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .vexpand(true)
        .hexpand(true)
        .child(&contenido)
        .build()
}

/// Construye la pestaña «Personalizar» con barra superior directa de 7 sub-pestañas pill
/// (Fondos vive ahora en su propia sección principal).
pub fn crear(apariencia: GBox) -> (GBox, Stack) {
    let raiz = GBox::new(Orientation::Vertical, 10);
    raiz.set_margin_top(12);
    let sub = Stack::new();
    sub.set_vexpand(true);
    sub.set_hexpand(true);
    sub.set_transition_type(gtk4::StackTransitionType::Crossfade);

    let scroll_ajustes = envolver_scroll(panel_ajustes_visuales());
    let scroll_docks = envolver_scroll(crate::ui_personalizar_extra::panel_docks());
    let scroll_cursores = envolver_scroll(crate::ui_cursores::panel());
    let scroll_atajos = envolver_scroll(crate::ui_personalizar_extra::panel_atajos());
    let scroll_sddm = envolver_scroll(crate::ui_avanzado::panel_sddm());
    let scroll_diversion = envolver_scroll(crate::ui_personalizar_extra::panel_diversion());

    let pestanas: Vec<(&str, &str)> = vec![
        ("colores", gea::idioma::tr("pers.tab_colores")),
        ("compositor", gea::idioma::tr("pers.tab_visuales")),
        ("docks", gea::idioma::tr("pers.tab_docks")),
        ("cursores", gea::idioma::tr("cat.cursores")),
        ("atajos", gea::idioma::tr("pers.tab_atajos")),
        ("sddm", gea::idioma::tr("pers.tab_sddm")),
        ("diversion", gea::idioma::tr("pers.tab_diversion")),
    ];

    sub.add_named(&apariencia, Some("colores"));
    sub.add_named(&scroll_ajustes, Some("compositor"));
    sub.add_named(&scroll_docks, Some("docks"));
    sub.add_named(&scroll_cursores, Some("cursores"));
    sub.add_named(&scroll_atajos, Some("atajos"));
    sub.add_named(&scroll_sddm, Some("sddm"));
    sub.add_named(&scroll_diversion, Some("diversion"));

    let barra = GBox::new(Orientation::Horizontal, 6);
    barra.set_margin_start(24);
    barra.set_margin_end(24);
    barra.set_margin_bottom(2);

    let mut botones: Vec<(String, Button)> = Vec::new();
    for (id, titulo) in &pestanas {
        let b = Button::with_label(titulo);
        b.add_css_class("gea-pill");
        if *id == "colores" {
            b.add_css_class("suggested-action");
        }
        barra.append(&b);
        botones.push(((*id).to_string(), b));
    }

    let botones_rc = std::rc::Rc::new(botones);
    for (id, b) in botones_rc.iter() {
        let id_sel = id.clone();
        let sub_c = sub.clone();
        let lista_b = botones_rc.clone();
        b.connect_clicked(move |_| {
            sub_c.set_visible_child_name(&id_sel);
            for (otro_id, otro_b) in lista_b.iter() {
                if otro_id == &id_sel {
                    otro_b.add_css_class("suggested-action");
                } else {
                    otro_b.remove_css_class("suggested-action");
                }
            }
        });
    }

    let barra_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .hexpand(true)
        .child(&barra)
        .build();

    raiz.append(&barra_scroll);
    raiz.append(&sub);
    (raiz, sub)
}
