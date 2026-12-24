//! Paneles GTK4 de Fase 5: `Docks y barras`, `Atajos de teclado` y `Diversión`.
//! Exponen tanto constructores de panel (`panel_*`) para las sub-pestañas directas de
//! `Personalizar` como diálogos modales (`abrir_dialogo_*`).

use gea::diversion::{self, ConfigDiversion};
use gea::docks_atajos::{self, ConfigDock, PresetDock, RegistroAtajos};
use gtk4::{prelude::*, Box as GBox, Button, CheckButton, Entry, Label, Orientation, Switch};
use std::cell::RefCell;
use std::rc::Rc;

fn texto(s: &str) -> Label {
    Label::builder()
        .label(s)
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build()
}

fn secundario(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("gea-muted");
    l
}

/// Panel reutilizable de preajustes de Docks/Barras (+ demo en vivo si Hyprland IPC responde).
pub fn panel_docks() -> GBox {
    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(24);
    c.set_margin_end(24);

    let tit = texto("Docks y barras · Preajustes");
    tit.add_css_class("gea-page-title");
    c.append(&tit);

    let cfg = Rc::new(RefCell::new(docks_atajos::cargar_dock_en(
        &docks_atajos::ruta_docks(),
    )));
    let estado = secundario(&format!("Estilo activo: {}", cfg.borrow().preset.nombre()));
    c.append(&estado);

    for preset in PresetDock::todos() {
        let card = GBox::new(Orientation::Vertical, 6);
        card.add_css_class("gea-card");
        let t = texto(preset.nombre());
        t.add_css_class("gea-card-title");
        card.append(&t);
        card.append(&secundario(preset.descripcion()));
        let fila = GBox::new(Orientation::Horizontal, 8);
        let btn_usar = Button::with_label("Usar este estilo");
        btn_usar.add_css_class("suggested-action");
        let btn_demo = Button::with_label("Vista previa en vivo");
        {
            let cfg_c = cfg.clone();
            let est = estado.clone();
            btn_usar.connect_clicked(move |_| {
                let nuevo = ConfigDock {
                    preset: *preset,
                    posicion: match preset {
                        PresetDock::DockLateral => "left".into(),
                        PresetDock::BarraMinimalista | PresetDock::IslasFlotantes => "top".into(),
                        PresetDock::MacosFlotante => "bottom".into(),
                    },
                    ..cfg_c.borrow().clone()
                };
                match docks_atajos::guardar_dock_en(&docks_atajos::ruta_docks(), &nuevo) {
                    Ok(()) => {
                        *cfg_c.borrow_mut() = nuevo;
                        est.set_label(&format!("Estilo guardado: {}", preset.nombre()));
                    }
                    Err(e) => est.set_label(&e),
                }
            });
        }
        {
            let est = estado.clone();
            btn_demo.connect_clicked(move |b| {
                match gea::preview::iniciar_demo_en_memoria(
                    preset.nombre(),
                    preset.comandos_preview_hyprland(),
                    None,
                ) {
                    Ok(demo) => {
                        let padre_w = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
                        crate::ui_tienda::mostrar_control_demo_en_vivo(padre_w, demo, None);
                    }
                    Err(e) => est.set_label(&e),
                }
            });
        }
        fila.append(&btn_usar);
        fila.append(&btn_demo);
        card.append(&fila);
        c.append(&card);
    }
    c
}

/// Panel reutilizable para ver, cambiar perfil activo y generar bloque idempotente de Atajos.
pub fn panel_atajos() -> GBox {
    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(24);
    c.set_margin_end(24);

    let tit = texto("Atajos de teclado · Perfiles");
    tit.add_css_class("gea-page-title");
    c.append(&tit);

    let reg = Rc::new(RefCell::new(docks_atajos::cargar_atajos_en(
        &docks_atajos::ruta_atajos(),
    )));
    let estado = secundario(&format!("Perfil activo: {}", reg.borrow().perfil_activo));
    c.append(&estado);

    let perfiles: Vec<_> = reg.borrow().perfiles.clone();
    for p in perfiles {
        let card = GBox::new(Orientation::Vertical, 6);
        card.add_css_class("gea-card");
        let t = texto(&p.nombre);
        t.add_css_class("gea-card-title");
        card.append(&t);
        for a in &p.atajos {
            card.append(&secundario(&format!(
                "{} + {} → {} ({})",
                a.modificadores, a.tecla, a.accion, a.descripcion
            )));
        }
        let btn_act = Button::with_label("Activar perfil y previsualizar bloque");
        btn_act.add_css_class("suggested-action");
        {
            let reg_c = reg.clone();
            let est = estado.clone();
            let pid = p.id.clone();
            let p_clone = p.clone();
            btn_act.connect_clicked(move |_| {
                let mut nuevo: RegistroAtajos = reg_c.borrow().clone();
                nuevo.perfil_activo = pid.clone();
                match (
                    docks_atajos::guardar_atajos_en(&docks_atajos::ruta_atajos(), &nuevo),
                    docks_atajos::renderizar_bloque_hyprland_conf(&p_clone),
                ) {
                    (Ok(()), Ok(bloque)) => {
                        *reg_c.borrow_mut() = nuevo;
                        est.set_label(&format!(
                            "Perfil «{}» guardado. Bloque listo para compositor:\n{bloque}",
                            p_clone.nombre
                        ));
                    }
                    (Err(e), _) | (_, Err(e)) => est.set_label(&e),
                }
            });
        }
        card.append(&btn_act);
        c.append(&card);
    }
    c
}

/// Panel reutilizable del módulo `Diversión` (hooks desacoplados del núcleo).
pub fn panel_diversion() -> GBox {
    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(24);
    c.set_margin_end(24);

    let tit = texto("Diversión · Ganchos opcionales");
    tit.add_css_class("gea-page-title");
    c.append(&tit);

    let card = GBox::new(Orientation::Vertical, 10);
    card.add_css_class("gea-card");
    let cfg = diversion::cargar_en(&diversion::ruta_diversion());
    let sw_hab = CheckButton::with_label("Activar módulo Diversión (hooks desacoplados)");
    sw_hab.set_active(cfg.habilitado);
    let sw_bienv = CheckButton::with_label("Pantalla / mensaje de bienvenida aleatorio");
    sw_bienv.set_active(cfg.bienvenida_aleatoria);
    let sw_ff = CheckButton::with_label("Ejecutar fastfetch temático al abrir terminal");
    sw_ff.set_active(cfg.fastfetch_tematico);
    let sw_img =
        CheckButton::with_label("Imagen/foto aleatoria al iniciar sesión o abrir terminal");
    sw_img.set_active(cfg.imagen_aleatoria_terminal);
    let sw_anime = CheckButton::with_label("Widgets, textos e iconos anime divertidos");
    sw_anime.set_active(cfg.widgets_anime);
    let ent_dir = Entry::builder()
        .placeholder_text("Carpeta absoluta de imágenes (opcional)")
        .text(cfg.carpeta_imagenes.as_deref().unwrap_or(""))
        .build();
    let ent_ff = Entry::builder()
        .placeholder_text("Estilo fastfetch (clasico, anime, minimal…)")
        .text(&cfg.estilo_fastfetch)
        .build();
    let fila_txt = GBox::new(Orientation::Horizontal, 8);
    let sw_txt = Switch::new();
    sw_txt.set_active(cfg.textos_e_iconos_divertidos);
    fila_txt.append(&texto("Textos e iconos divertidos en un clic"));
    fila_txt.append(&sw_txt);

    let estado = secundario(
        "Los hooks se guardan en diversion.json y nunca modifican archivos del sistema sin tu acción.",
    );
    let btn_guardar = Button::with_label("Guardar ajustes de Diversión");
    btn_guardar.add_css_class("suggested-action");

    card.append(&sw_hab);
    card.append(&sw_bienv);
    card.append(&sw_ff);
    card.append(&sw_img);
    card.append(&ent_dir);
    card.append(&ent_ff);
    card.append(&sw_anime);
    card.append(&fila_txt);
    card.append(&btn_guardar);
    card.append(&estado);
    c.append(&card);

    {
        let est = estado.clone();
        btn_guardar.connect_clicked(move |_| {
            let dir_txt = ent_dir.text().trim().to_string();
            let nuevo = ConfigDiversion {
                habilitado: sw_hab.is_active(),
                bienvenida_aleatoria: sw_bienv.is_active(),
                fastfetch_tematico: sw_ff.is_active(),
                imagen_aleatoria_terminal: sw_img.is_active(),
                carpeta_imagenes: (!dir_txt.is_empty()).then_some(dir_txt),
                estilo_fastfetch: {
                    let s = ent_ff.text().trim().to_string();
                    if s.is_empty() {
                        "clasico".into()
                    } else {
                        s
                    }
                },
                widgets_anime: sw_anime.is_active(),
                textos_e_iconos_divertidos: sw_txt.is_active(),
            };
            match diversion::guardar_en(&diversion::ruta_diversion(), &nuevo) {
                Ok(()) => est.set_label(&format!(
                    "Guardado. Snippet opcional:\n{}",
                    diversion::generar_snippet_hook(&nuevo)
                )),
                Err(e) => est.set_label(&e),
            }
        });
    }
    c
}

#[allow(dead_code)]
pub fn abrir_dialogo_docks(padre: &Button) {
    abrir_modal(padre, "Docks y barras · Preajustes", panel_docks());
}

#[allow(dead_code)]
pub fn abrir_dialogo_atajos(padre: &Button) {
    abrir_modal(padre, "Atajos de teclado · Perfiles", panel_atajos());
}

#[allow(dead_code)]
pub fn abrir_dialogo_diversion(padre: &Button) {
    abrir_modal(padre, "Diversión · Ganchos opcionales", panel_diversion());
}

fn abrir_modal(padre: &Button, titulo: &str, contenido: GBox) {
    let d = gtk4::Dialog::builder()
        .title(titulo)
        .modal(true)
        .default_width(660)
        .default_height(520)
        .build();
    if let Some(w) = padre.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    d.connect_response(|d, _| d.close());
    d.content_area().append(&contenido);
    d.present();
}
