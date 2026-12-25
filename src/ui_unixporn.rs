//! Diálogo / panel GTK4 para el escáner incremental de `r/unixporn` con historial persistente.

use gea::{galeria, previews, rutas, unixporn};
use gtk4::{
    glib, prelude::*, Box as GBox, Button, FlowBox, Label, Orientation, Picture, ScrolledWindow,
    Switch,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

fn texto(s: &str) -> Label {
    Label::builder().label(s).xalign(0.0).wrap(true).build()
}

fn secundario(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("dim-label");
    l
}

fn fondo<T: Send + 'static>(
    trabajo: impl FnOnce() -> T + Send + 'static,
    fin: impl FnOnce(T) + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(trabajo());
    });
    let mut fin = Some(fin);
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        match rx.try_recv() {
            Ok(r) => {
                if let Some(f) = fin.take() {
                    f(r);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        }
    });
}

fn formatear_hora(unix: u64) -> String {
    if unix == 0 {
        return "Nunca".into();
    }
    let ahora = unixporn::ahora_unix();
    let dif = ahora.saturating_sub(unix);
    if dif < 60 {
        "Hace menos de 1 min".into()
    } else if dif < 3600 {
        format!("Hace {} min", dif / 60)
    } else if dif < 86400 {
        format!("Hace {} h", dif / 3600)
    } else {
        format!("Hace {} d", dif / 86400)
    }
}

fn miniatura_post(post_id: String, imagen_url: Option<String>) -> Picture {
    let pic = Picture::new();
    pic.set_size_request(-1, 128);
    pic.set_can_shrink(true);
    pic.add_css_class("gea-preview-box");
    let Some(url) = imagen_url else {
        return pic;
    };
    let clave = format!("unixporn_{post_id}");
    if let Some(p) = previews::buscar_en_cache(&rutas::dir_previews(), &clave) {
        pic.set_filename(Some(&p));
        return pic;
    }
    let debil = pic.downgrade();
    fondo(
        move || unixporn::descargar_imagen_para_paleta(&url, &post_id),
        move |res| {
            if let (Ok(p), Some(widget)) = (res, debil.upgrade()) {
                widget.set_filename(Some(&p));
            }
        },
    );
    pic
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FiltroEstado {
    Todos,
    Nuevos,
    Dotfiles,
    Favoritos,
}

/// Abre la vista dedicada de `r/unixporn` con historial persistente, auto-escaneo y
/// extracción de paleta hacia `Personalizar → Colores y tema`.
pub fn abrir_dialogo_unixporn(
    ancla: &Button,
    on_extraer_paleta: Rc<dyn Fn(PathBuf)>,
    on_actualizar_contador: Rc<dyn Fn(usize)>,
) {
    let ruta = unixporn::ruta_historial();
    let hist = Rc::new(RefCell::new(unixporn::cargar(&ruta).unwrap_or_default()));
    let estado_filtro = Rc::new(Cell::new(FiltroEstado::Todos));
    let entorno_filtro = Rc::new(RefCell::new("Todos".to_string()));
    let escaneando = Rc::new(Cell::new(false));

    let d = gtk4::Dialog::builder()
        .title("r/unixporn · Historial persistente")
        .modal(true)
        .default_width(960)
        .default_height(700)
        .build();
    if let Some(w) = ancla.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    let dlg_c = d.clone();
    d.connect_response(move |_, _| dlg_c.close());

    let raiz = GBox::new(Orientation::Vertical, 10);
    raiz.set_margin_top(16);
    raiz.set_margin_bottom(14);
    raiz.set_margin_start(18);
    raiz.set_margin_end(18);

    // Cabecera de control
    let cab = GBox::new(Orientation::Horizontal, 10);
    let titulo = texto("r/unixporn · Descubrimientos e historial local");
    titulo.add_css_class("gea-card-title");
    titulo.set_hexpand(true);
    let sw_lbl = secundario("Auto-escaneo");
    let sw_auto = Switch::new();
    sw_auto.set_active(hist.borrow().config.auto_escaneo);
    sw_auto.set_valign(gtk4::Align::Center);
    let btn_escanear = Button::with_label("Escanear ahora");
    btn_escanear.add_css_class("suggested-action");
    let btn_leido = Button::with_label("Marcar leído");
    let btn_limpiar = Button::with_label("Limpiar no fav.");
    cab.append(&titulo);
    cab.append(&sw_lbl);
    cab.append(&sw_auto);
    cab.append(&btn_leido);
    cab.append(&btn_limpiar);
    cab.append(&btn_escanear);
    raiz.append(&cab);

    let estado_lbl = secundario("");
    raiz.append(&estado_lbl);

    // Filtros de estado
    let fila_estado = GBox::new(Orientation::Horizontal, 6);
    let mut btns_estado: Vec<(FiltroEstado, Button)> = Vec::new();
    for (fe, nom) in [
        (FiltroEstado::Todos, "Todo el historial"),
        (FiltroEstado::Nuevos, "Nuevos"),
        (FiltroEstado::Dotfiles, "Con dotfiles"),
        (FiltroEstado::Favoritos, "Favoritos"),
    ] {
        let b = Button::with_label(nom);
        b.add_css_class("gea-pill");
        if fe == FiltroEstado::Todos {
            b.add_css_class("suggested-action");
        }
        fila_estado.append(&b);
        btns_estado.push((fe, b));
    }
    raiz.append(&fila_estado);

    // Filtros de entorno
    let fila_ent = GBox::new(Orientation::Horizontal, 6);
    let mut btns_ent: Vec<(String, Button)> = Vec::new();
    for env in ["Todos", "Hyprland", "KDE", "Niri", "OC"] {
        let b = Button::with_label(env);
        b.add_css_class("gea-pill");
        if env == "Todos" {
            b.add_css_class("suggested-action");
        }
        fila_ent.append(&b);
        btns_ent.push((env.to_string(), b));
    }
    raiz.append(&fila_ent);

    let grilla = FlowBox::new();
    grilla.set_selection_mode(gtk4::SelectionMode::None);
    grilla.set_homogeneous(true);
    grilla.set_min_children_per_line(2);
    grilla.set_max_children_per_line(2);
    grilla.set_column_spacing(12);
    grilla.set_row_spacing(12);
    grilla.set_valign(gtk4::Align::Start);

    let scroll = ScrolledWindow::builder()
        .child(&grilla)
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    raiz.append(&scroll);
    d.content_area().append(&raiz);

    type PintarCb = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
    let pintar: PintarCb = Rc::new(RefCell::new(None));
    let pintar_impl: Rc<dyn Fn()> = Rc::new({
        let grilla = grilla.clone();
        let hist = hist.clone();
        let estado_filtro = estado_filtro.clone();
        let entorno_filtro = entorno_filtro.clone();
        let estado_lbl = estado_lbl.clone();
        let on_extraer_paleta = on_extraer_paleta.clone();
        let on_actualizar_contador = on_actualizar_contador.clone();
        let pintar_ref = pintar.clone();
        let dlg_close = d.clone();
        let ruta = ruta.clone();
        move || {
            while let Some(child) = grilla.first_child() {
                grilla.remove(&child);
            }
            let h = hist.borrow();
            let nuevos_total = h.contar_nuevos();
            on_actualizar_contador(nuevos_total);
            let intervalo = h.config.intervalo_min;
            let ult = formatear_hora(h.ultimo_escaneo_unix);
            estado_lbl.set_label(&format!(
                "{} en historial · {nuevos_total} nuevos · Último escaneo: {ult} (cada {intervalo} min)",
                h.entradas.len()
            ));

            let fe = estado_filtro.get();
            let ent = entorno_filtro.borrow().clone();
            let filtradas: Vec<_> = h
                .entradas
                .iter()
                .filter(|p| match fe {
                    FiltroEstado::Todos => true,
                    FiltroEstado::Nuevos => p.es_nuevo,
                    FiltroEstado::Dotfiles => p.tiene_dotfiles(),
                    FiltroEstado::Favoritos => p.favorito,
                })
                .filter(|p| p.coincide_entorno(&ent))
                .cloned()
                .collect();
            drop(h);

            if filtradas.is_empty() {
                let c = GBox::new(Orientation::Vertical, 6);
                c.add_css_class("gea-card");
                let t = texto("No hay publicaciones que coincidan con este filtro.");
                t.add_css_class("gea-card-title");
                c.append(&t);
                c.append(&secundario(
                    "Pulsa «Escanear ahora» para consultar el feed público de r/unixporn.",
                ));
                grilla.insert(&c, -1);
                return;
            }

            for post in filtradas.into_iter().take(60) {
                let card = GBox::new(Orientation::Vertical, 8);
                card.add_css_class("gea-card");
                card.set_hexpand(true);
                card.append(&miniatura_post(
                    post.post_id.clone(),
                    post.imagen_url.clone(),
                ));

                let tit = texto(&post.titulo);
                tit.add_css_class("gea-card-title");
                tit.set_lines(2);
                tit.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                card.append(&tit);

                // Chips: Nuevo + clasificación + etiquetas
                let chips = GBox::new(Orientation::Horizontal, 6);
                if post.es_nuevo {
                    let b = Label::new(Some("Nuevo"));
                    b.add_css_class("gea-pill");
                    chips.append(&b);
                }
                let clasif_txt = if post.tiene_dotfiles() {
                    if let Some(lic) = &post.licencia_repo {
                        format!("Dotfiles detectados · {lic}")
                    } else {
                        "Dotfiles detectados".to_string()
                    }
                } else {
                    "Solo inspiración".to_string()
                };
                let chip_cls = Label::new(Some(&clasif_txt));
                chip_cls.add_css_class("gea-pill");
                chips.append(&chip_cls);
                for tag in post.etiquetas.iter().take(3) {
                    let t = Label::new(Some(tag));
                    t.add_css_class("dim-label");
                    chips.append(&t);
                }
                card.append(&chips);

                card.append(&secundario(&format!(
                    "u/{} · {} votos · {}",
                    if post.autor.is_empty() {
                        "autor"
                    } else {
                        post.autor.as_str()
                    },
                    post.votos,
                    formatear_hora(post.fecha_publicacion)
                )));

                let acciones = GBox::new(Orientation::Horizontal, 6);
                let btn_fav = Button::with_label(if post.favorito { "★ Fav" } else { "☆ Fav" });
                {
                    let h = hist.clone();
                    let pid = post.post_id.clone();
                    let nuevo_fav = !post.favorito;
                    let r = ruta.clone();
                    let pr = pintar_ref.clone();
                    let est = estado_lbl.clone();
                    btn_fav.connect_clicked(move |_| {
                        {
                            let mut g = h.borrow_mut();
                            unixporn::marcar_favorito(&mut g, &pid, nuevo_fav);
                            if let Err(e) = unixporn::guardar(&r, &g) {
                                est.set_label(&e);
                                return;
                            }
                        }
                        if let Some(f) = pr.borrow().as_ref() {
                            f();
                        }
                    });
                }
                acciones.append(&btn_fav);

                if let Some(repo) = post.repo_principal.clone() {
                    let btn_guardar = Button::with_label("Guardar repo");
                    btn_guardar.add_css_class("suggested-action");
                    let est = estado_lbl.clone();
                    btn_guardar.connect_clicked(move |b| match galeria::guardar_url(&repo, true) {
                        Ok(_) => {
                            b.set_label("Guardado");
                            b.set_sensitive(false);
                            est.set_label("Repositorio añadido a Mi biblioteca.");
                        }
                        Err(e) => est.set_label(&e),
                    });
                    acciones.append(&btn_guardar);
                } else if !post.comentarios_revisados {
                    let btn_op = Button::with_label("Buscar repo (OP)");
                    let r = ruta.clone();
                    let pid = post.post_id.clone();
                    let h = hist.clone();
                    let est = estado_lbl.clone();
                    let pr = pintar_ref.clone();
                    btn_op.connect_clicked(move |b| {
                        b.set_sensitive(false);
                        est.set_label("Buscando enlace de dotfiles en comentario del autor...");
                        let r2 = r.clone();
                        let r3 = r.clone();
                        let pid2 = pid.clone();
                        let h2 = h.clone();
                        let est2 = est.clone();
                        let pr2 = pr.clone();
                        let b2 = b.clone();
                        fondo(
                            move || unixporn::buscar_repo_en_comentarios(&r2, &pid2),
                            move |res| {
                                b2.set_sensitive(true);
                                match res {
                                    Ok(Some(url)) => {
                                        est2.set_label(&format!("Repo detectado: {url}"));
                                    }
                                    Ok(None) => {
                                        est2.set_label(
                                            "El autor no dejó un repo en los comentarios.",
                                        );
                                    }
                                    Err(e) => est2.set_label(&e),
                                }
                                if let Ok(cargado) = unixporn::cargar(&r3) {
                                    *h2.borrow_mut() = cargado;
                                }
                                if let Some(f) = pr2.borrow().as_ref() {
                                    f();
                                }
                            },
                        );
                    });
                    acciones.append(&btn_op);
                }

                if let Some(img_url) = post.imagen_url.clone() {
                    let btn_pal = Button::with_label("Extraer paleta");
                    let pid = post.post_id.clone();
                    let est = estado_lbl.clone();
                    let cb = on_extraer_paleta.clone();
                    let dc = dlg_close.clone();
                    btn_pal.connect_clicked(move |b| {
                        b.set_sensitive(false);
                        est.set_label("Descargando captura para extraer paleta...");
                        let u = img_url.clone();
                        let pid2 = pid.clone();
                        let est2 = est.clone();
                        let cb2 = cb.clone();
                        let dc2 = dc.clone();
                        let b2 = b.clone();
                        fondo(
                            move || unixporn::descargar_imagen_para_paleta(&u, &pid2),
                            move |res| {
                                b2.set_sensitive(true);
                                match res {
                                    Ok(path) => {
                                        cb2(path);
                                        dc2.close();
                                    }
                                    Err(e) => est2.set_label(&e),
                                }
                            },
                        );
                    });
                    acciones.append(&btn_pal);
                }

                let btn_post = Button::with_label("Abrir");
                let perm = post.permalink.clone();
                btn_post.connect_clicked(move |_| {
                    let _ = gtk4::gio::AppInfo::launch_default_for_uri(
                        &perm,
                        None::<&gtk4::gio::AppLaunchContext>,
                    );
                });
                acciones.append(&btn_post);

                card.append(&acciones);
                grilla.insert(&card, -1);
            }
        }
    });
    *pintar.borrow_mut() = Some(pintar_impl.clone());

    // Conectar botones de filtro de estado
    let btns_estado_rc = Rc::new(btns_estado);
    for (fe, b) in btns_estado_rc.iter() {
        let fe_sel = *fe;
        let estado_filtro = estado_filtro.clone();
        let lista = btns_estado_rc.clone();
        let p = pintar_impl.clone();
        b.connect_clicked(move |_| {
            estado_filtro.set(fe_sel);
            for (otro, ob) in lista.iter() {
                if *otro == fe_sel {
                    ob.add_css_class("suggested-action");
                } else {
                    ob.remove_css_class("suggested-action");
                }
            }
            p();
        });
    }

    // Conectar botones de filtro de entorno
    let btns_ent_rc = Rc::new(btns_ent);
    for (env, b) in btns_ent_rc.iter() {
        let env_sel = env.clone();
        let entorno_filtro = entorno_filtro.clone();
        let lista = btns_ent_rc.clone();
        let p = pintar_impl.clone();
        b.connect_clicked(move |_| {
            *entorno_filtro.borrow_mut() = env_sel.clone();
            for (otro, ob) in lista.iter() {
                if otro == &env_sel {
                    ob.add_css_class("suggested-action");
                } else {
                    ob.remove_css_class("suggested-action");
                }
            }
            p();
        });
    }

    // Conectar toggle auto-escaneo
    {
        let h = hist.clone();
        let r = ruta.clone();
        let est = estado_lbl.clone();
        sw_auto.connect_state_set(move |_, activo| {
            h.borrow_mut().config.auto_escaneo = activo;
            if let Err(e) = unixporn::guardar(&r, &h.borrow()) {
                est.set_label(&e);
            }
            glib::Propagation::Proceed
        });
    }

    // Marcar leído y limpiar no favoritos
    {
        let h = hist.clone();
        let r = ruta.clone();
        let p = pintar_impl.clone();
        let est = estado_lbl.clone();
        btn_leido.connect_clicked(move |_| {
            let n = unixporn::marcar_todo_leido(&mut h.borrow_mut());
            if let Err(e) = unixporn::guardar(&r, &h.borrow()) {
                est.set_label(&e);
                return;
            }
            est.set_label(&format!("{n} publicaciones marcadas como leídas."));
            p();
        });
    }
    {
        let h = hist.clone();
        let r = ruta.clone();
        let p = pintar_impl.clone();
        let est = estado_lbl.clone();
        btn_limpiar.connect_clicked(move |_| {
            let n = unixporn::limpiar_no_favoritos(&mut h.borrow_mut());
            if let Err(e) = unixporn::guardar(&r, &h.borrow()) {
                est.set_label(&e);
                return;
            }
            est.set_label(&format!("{n} entradas no favoritas eliminadas."));
            p();
        });
    }

    // Acción de escaneo reutilizable
    let lanzar_escaneo: Rc<dyn Fn()> = Rc::new({
        let escaneando = escaneando.clone();
        let btn = btn_escanear.clone();
        let est = estado_lbl.clone();
        let h = hist.clone();
        let r = ruta.clone();
        let p = pintar_impl.clone();
        move || {
            if escaneando.replace(true) {
                return;
            }
            btn.set_sensitive(false);
            est.set_label("Consultando r/unixporn de forma segura...");
            let esc = escaneando.clone();
            let b = btn.clone();
            let est2 = est.clone();
            let h2 = h.clone();
            let r2 = r.clone();
            let p2 = p.clone();
            let r_bg = r.clone();
            fondo(
                move || unixporn::escanear_y_guardar(&r_bg, "new"),
                move |res| {
                    esc.set(false);
                    b.set_sensitive(true);
                    match res {
                        Ok(info) => {
                            if let Ok(cargado) = unixporn::cargar(&r2) {
                                *h2.borrow_mut() = cargado;
                            }
                            p2();
                            let extra = info.aviso.map(|a| format!(" · {a}")).unwrap_or_default();
                            est2.set_label(&format!(
                                "{} nuevos · {} actualizados ({}){extra}",
                                info.nuevos, info.actualizados, info.fuente_usada
                            ));
                        }
                        Err(e) => {
                            est2.set_label(&e);
                        }
                    }
                },
            );
        }
    });

    {
        let s = lanzar_escaneo.clone();
        btn_escanear.connect_clicked(move |_| s());
    }

    pintar_impl();
    if unixporn::debe_escanear(&hist.borrow(), unixporn::ahora_unix()) {
        lanzar_escaneo();
    }
    d.present();
}

/// Arranca el temporizador ligero en segundo plano de `r/unixporn` mientras Gea esté abierto,
/// actualizando el contador de hallazgos nuevos en el pill del Explorador.
pub fn iniciar_auto_escaneo_fondo(ancla: &gtk4::Widget, on_actualizar_contador: Rc<dyn Fn(usize)>) {
    let ruta = unixporn::ruta_historial();
    if let Ok(h) = unixporn::cargar(&ruta) {
        on_actualizar_contador(h.contar_nuevos());
    }
    let debil = ancla.downgrade();
    let activo = Rc::new(Cell::new(false));
    let hacer_tick: Rc<dyn Fn()> = Rc::new({
        let ruta = ruta.clone();
        let on_cnt = on_actualizar_contador.clone();
        let activo = activo.clone();
        move || {
            if activo.get() {
                return;
            }
            let Ok(hist) = unixporn::cargar(&ruta) else {
                return;
            };
            if !unixporn::debe_escanear(&hist, unixporn::ahora_unix()) {
                on_cnt(hist.contar_nuevos());
                return;
            }
            activo.set(true);
            let r_bg = ruta.clone();
            let r_ui = ruta.clone();
            let on_cnt = on_cnt.clone();
            let act = activo.clone();
            fondo(
                move || unixporn::escanear_y_guardar(&r_bg, "new"),
                move |_| {
                    act.set(false);
                    if let Ok(h) = unixporn::cargar(&r_ui) {
                        on_cnt(h.contar_nuevos());
                    }
                },
            );
        }
    });
    // Comprobación inicial no bloqueante al mapear el Catálogo
    {
        let tick = hacer_tick.clone();
        let una_vez = Cell::new(true);
        ancla.connect_map(move |_| {
            if una_vez.replace(false) {
                tick();
            }
        });
    }
    // Temporizador periódico cada 60 s (solo consulta red cuando toca según intervalo_min)
    glib::timeout_add_local(std::time::Duration::from_secs(60), move || {
        if debil.upgrade().is_none() {
            return glib::ControlFlow::Break;
        }
        hacer_tick();
        glib::ControlFlow::Continue
    });
}
