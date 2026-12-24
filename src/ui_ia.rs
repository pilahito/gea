//! Interfaz GTK4 para IA local (motores/runtimes, modelos `.gguf`, compatibilidad RAM/VRAM,
//! descargas reanudables, mini consola de prueba y lanzadores comunitarios).

use gea::ia_local::{self, HardwareIa, RecursoIa, TipoRecursoIa};
use gtk4::{
    glib, prelude::*, Box as GBox, Button, CheckButton, Entry, Label, Orientation, ProgressBar,
    ScrolledWindow,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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

fn fondo<T: Send + 'static, F: FnOnce() -> T + Send + 'static, U: FnOnce(T) + 'static>(
    trabajo: F,
    listo: U,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(trabajo());
    });
    let mut listo = Some(listo);
    glib::idle_add_local(move || match rx.try_recv() {
        Ok(v) => {
            if let Some(f) = listo.take() {
                f(v);
            }
            glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
    });
}

fn limpiar_box(b: &GBox) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

/// Abre el panel de IA local (catálogo curado + búsqueda Hugging Face `.gguf` + descargas).
pub fn abrir_dialogo_ia_local(padre: &Button) {
    let d = gtk4::Dialog::builder()
        .title("IA local · Motores y modelos GGUF")
        .modal(true)
        .default_width(780)
        .default_height(640)
        .build();
    if let Some(w) = padre.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    d.connect_response(|d, _| d.close());
    let panel = construir_panel_ia_local();
    d.content_area().append(&panel);
    d.present();
}

/// Construye el panel reutilizable de IA local (para modal o pestaña).
pub fn construir_panel_ia_local() -> GBox {
    let raiz = GBox::new(Orientation::Vertical, 12);
    raiz.set_margin_top(14);
    raiz.set_margin_bottom(14);
    raiz.set_margin_start(16);
    raiz.set_margin_end(16);

    let hw = Rc::new(RefCell::new(HardwareIa {
        ram_total_mb: 0,
        vram_total_mb: 0,
        gpu_nombre: "Detectando…".into(),
    }));
    let lbl_hw = texto("Detectando RAM y VRAM local…");
    lbl_hw.add_css_class("gea-card");
    raiz.append(&lbl_hw);

    let barra_filtro = GBox::new(Orientation::Horizontal, 8);
    let q_entry = Entry::builder()
        .placeholder_text("Filtrar catálogo o buscar .gguf en Hugging Face…")
        .hexpand(true)
        .build();
    let btn_hf = Button::with_label("Buscar en Hugging Face");
    let solo_lic = CheckButton::with_label("Solo licencia declarada");
    solo_lic.set_active(true);
    barra_filtro.append(&q_entry);
    barra_filtro.append(&solo_lic);
    barra_filtro.append(&btn_hf);
    raiz.append(&barra_filtro);

    let estado = secundario(&format!(
        "Modelos guardados en: {}",
        gea::rutas::dir_modelos().display()
    ));
    raiz.append(&estado);

    let lista_box = GBox::new(Orientation::Vertical, 10);
    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&lista_box)
        .build();
    raiz.append(&scroll);

    let recursos_hf: Rc<RefCell<Vec<RecursoIa>>> = Rc::new(RefCell::new(Vec::new()));
    let pintar: Rc<dyn Fn()> = Rc::new({
        let lista_box = lista_box.clone();
        let hw = hw.clone();
        let q_entry = q_entry.clone();
        let solo_lic = solo_lic.clone();
        let recursos_hf = recursos_hf.clone();
        let estado = estado.clone();
        move || {
            limpiar_box(&lista_box);
            let hw_now = hw.borrow().clone();
            let q = q_entry.text().to_string();
            let lic = solo_lic.is_active();

            let mut todos = ia_local::catalogo_curado();
            todos.extend(recursos_hf.borrow().iter().cloned());

            let motores = ia_local::filtrar_recursos(&todos, Some(TipoRecursoIa::Motor), lic, &q);
            let modelos = ia_local::filtrar_recursos(&todos, Some(TipoRecursoIa::Modelo), lic, &q);

            if !motores.is_empty() {
                let h = texto("Motores y runtimes locales");
                h.add_css_class("gea-card-title");
                lista_box.append(&h);
                for r in motores {
                    lista_box.append(&tarjeta_recurso_ia(r, &hw_now, estado.clone()));
                }
            }
            if !modelos.is_empty() {
                let h = texto("Modelos .gguf");
                h.add_css_class("gea-card-title");
                lista_box.append(&h);
                for r in modelos {
                    lista_box.append(&tarjeta_recurso_ia(r, &hw_now, estado.clone()));
                }
            }
            if lista_box.first_child().is_none() {
                lista_box.append(&secundario(
                    "No hay resultados con estos filtros. Prueba a desactivar «Solo licencia declarada» o buscar en Hugging Face.",
                ));
            }
        }
    });

    {
        let hw = hw.clone();
        let lbl_hw = lbl_hw.clone();
        let pintar = pintar.clone();
        fondo(ia_local::detectar_hardware_ia, move |detectado| {
            lbl_hw.set_label(&format!("Hardware detectado · {}", detectado.resumen()));
            *hw.borrow_mut() = detectado;
            pintar();
        });
    }
    {
        let p = pintar.clone();
        q_entry.connect_changed(move |_| p());
    }
    {
        let p = pintar.clone();
        solo_lic.connect_toggled(move |_| p());
    }
    {
        let q_entry = q_entry.clone();
        let recursos_hf = recursos_hf.clone();
        let estado = estado.clone();
        let pintar = pintar.clone();
        btn_hf.connect_clicked(move |b| {
            let consulta = q_entry.text().trim().to_string();
            if consulta.is_empty() {
                estado.set_label(
                    "Escribe un término (p. ej. qwen, mistral, llama) para buscar en Hugging Face.",
                );
                return;
            }
            b.set_sensitive(false);
            estado.set_label(&format!("Buscando modelos .gguf para «{consulta}»…"));
            let b = b.clone();
            let est = estado.clone();
            let hf = recursos_hf.clone();
            let p = pintar.clone();
            fondo(
                move || ia_local::buscar_huggingface_gguf(&consulta),
                move |res| {
                    b.set_sensitive(true);
                    match res {
                        Ok(lista) => {
                            est.set_label(&format!(
                                "{} modelo(s) .gguf encontrados en Hugging Face.",
                                lista.len()
                            ));
                            *hf.borrow_mut() = lista;
                            p();
                        }
                        Err(e) => est.set_label(&format!("Búsqueda Hugging Face: {e}")),
                    }
                },
            );
        });
    }

    // Mini consola rápida para probar un runtime local activo (llama-server / Ollama) y ver hooks MCP.
    let exp_mcp = gtk4::Expander::new(Some("Consola de prueba rápida y ganchos MCP"));
    let box_mcp = GBox::new(Orientation::Vertical, 6);
    box_mcp.set_margin_top(6);
    let fila_pr = GBox::new(Orientation::Horizontal, 8);
    let ent_pr = Entry::builder()
        .placeholder_text(
            "Escribe una pregunta de prueba para llama-server (:8080) u Ollama (:11434)…",
        )
        .hexpand(true)
        .build();
    let btn_pr = Button::with_label("Probar");
    let salida_pr = secundario(&format!(
        "Hooks MCP registrados: {}",
        ia_local::herramientas_mcp_gea()
            .into_iter()
            .map(|h| h.nombre)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    fila_pr.append(&ent_pr);
    fila_pr.append(&btn_pr);
    box_mcp.append(&fila_pr);
    box_mcp.append(&salida_pr);
    {
        let ent = ent_pr.clone();
        let out = salida_pr.clone();
        btn_pr.connect_clicked(move |b| {
            let prompt = ent.text().to_string();
            b.set_sensitive(false);
            out.set_label("Consultando servidor local…");
            let b = b.clone();
            let o = out.clone();
            fondo(
                move || ia_local::probar_asistente_local(&prompt),
                move |res| {
                    b.set_sensitive(true);
                    match res {
                        Ok(txt) => o.set_label(&txt),
                        Err(e) => o.set_label(&e),
                    }
                },
            );
        });
    }
    exp_mcp.set_child(Some(&box_mcp));
    raiz.append(&exp_mcp);

    pintar();
    raiz
}

fn tarjeta_recurso_ia(r: RecursoIa, hw: &HardwareIa, estado: Label) -> GBox {
    let card = GBox::new(Orientation::Vertical, 6);
    card.add_css_class("gea-card");

    let cab = GBox::new(Orientation::Horizontal, 8);
    let tit = texto(&r.nombre);
    tit.add_css_class("gea-card-title");
    tit.set_hexpand(true);
    let compat = ia_local::evaluar_compatibilidad(hw, &r);
    let chip = Label::new(Some(compat.etiqueta()));
    chip.add_css_class("gea-pill");
    cab.append(&tit);
    cab.append(&chip);
    card.append(&cab);

    card.append(&texto(&r.descripcion));
    let lic_txt = r.licencia.as_deref().unwrap_or("Sin licencia declarada");
    let tam_txt = if r.tamano_mb > 0 {
        format!("{} MB", r.tamano_mb)
    } else {
        "Variable".into()
    };
    card.append(&secundario(&format!(
        "{} · {} · Licencia: {} · Tamaño: {}",
        r.tipo.etiqueta(),
        r.autor,
        lic_txt,
        tam_txt
    )));

    let fila = GBox::new(Orientation::Horizontal, 8);
    let prog = ProgressBar::new();
    prog.set_visible(false);
    prog.set_hexpand(true);

    if let (Some(url_desc), Some(archivo)) = (r.descarga_url.clone(), r.archivo.clone()) {
        let btn_desc = Button::with_label("Descargar");
        btn_desc.add_css_class("suggested-action");
        let btn_pausa = Button::with_label("Pausar");
        btn_pausa.set_visible(false);
        let cancel = Rc::new(RefCell::new(Arc::new(AtomicBool::new(false))));
        let sha = r.sha256.clone();

        {
            let cancel_p = cancel.clone();
            btn_pausa.connect_clicked(move |_| {
                cancel_p.borrow().store(true, Ordering::Relaxed);
            });
        }
        {
            let est = estado.clone();
            let bp = btn_pausa.clone();
            let pr = prog.clone();
            let cancel_d = cancel.clone();
            btn_desc.connect_clicked(move |b| {
                let flag = Arc::new(AtomicBool::new(false));
                *cancel_d.borrow_mut() = flag.clone();
                b.set_sensitive(false);
                bp.set_visible(true);
                pr.set_visible(true);
                pr.set_fraction(0.1);
                est.set_label(&format!(
                    "Descargando {archivo} (con soporte de reanudación)…"
                ));
                let url_h = url_desc.clone();
                let arch_h = archivo.clone();
                let sha_h = sha.clone();
                let pr_tick = pr.clone();
                let flag_tick = flag.clone();
                let est_done = est.clone();
                let b_done = b.clone();
                let bp_done = bp.clone();
                let pr_done = pr.clone();
                glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
                    if flag_tick.load(Ordering::Relaxed) || !bp_done.is_visible() {
                        return glib::ControlFlow::Break;
                    }
                    pr_tick.pulse();
                    glib::ControlFlow::Continue
                });
                let bp_end = bp.clone();
                fondo(
                    move || {
                        ia_local::descargar_modelo_reanudable(
                            &url_h,
                            &arch_h,
                            &gea::rutas::dir_modelos(),
                            sha_h.as_deref(),
                            flag,
                        )
                    },
                    move |res| {
                        b_done.set_sensitive(true);
                        bp_end.set_visible(false);
                        match res {
                            Ok(p) => {
                                pr_done.set_fraction(1.0);
                                est_done.set_label(&format!("Modelo guardado en {}", p.display()));
                                b_done.set_label("Descargado");
                            }
                            Err(e) => {
                                pr_done.set_visible(false);
                                est_done.set_label(&e);
                                if e.contains("pausada") {
                                    b_done.set_label("Reanudar");
                                }
                            }
                        }
                    },
                );
            });
        }
        fila.append(&btn_desc);
        fila.append(&btn_pausa);
    }

    if r.url.starts_with("https://") {
        fila.append(&gtk4::LinkButton::with_label(&r.url, "Abrir proyecto"));
    }
    card.append(&fila);
    card.append(&prog);
    card
}

/// Sección de modelos locales descargados y lanzadores comunitarios para Mi biblioteca.
pub fn seccion_biblioteca_ia_y_lanzadores() -> GBox {
    let cont = GBox::new(Orientation::Vertical, 10);

    let card_mod = GBox::new(Orientation::Vertical, 6);
    card_mod.add_css_class("gea-card");
    let tit_mod = texto("IA local · Modelos descargados");
    tit_mod.add_css_class("gea-card-title");
    card_mod.append(&tit_mod);
    let est_mod = secundario("");
    let lista_mod = GBox::new(Orientation::Vertical, 6);
    let fila_cab = GBox::new(Orientation::Horizontal, 8);
    let btn_abrir_ia = Button::with_label("Explorar IA local");
    btn_abrir_ia.add_css_class("suggested-action");
    btn_abrir_ia.connect_clicked(abrir_dialogo_ia_local);
    let btn_ref = Button::with_label("Refrescar");
    fila_cab.append(&btn_abrir_ia);
    fila_cab.append(&btn_ref);
    card_mod.append(&fila_cab);
    card_mod.append(&est_mod);
    card_mod.append(&lista_mod);

    let refrescar: Rc<dyn Fn()> = Rc::new({
        let lista_mod = lista_mod.clone();
        let est_mod = est_mod.clone();
        move || {
            limpiar_box(&lista_mod);
            let dir = gea::rutas::dir_modelos();
            let modelos = ia_local::listar_modelos_locales(&dir);
            let total = ia_local::espacio_ocupado_bytes(&dir);
            est_mod.set_label(&format!(
                "Espacio ocupado: {} · Carpeta: {}",
                ia_local::formatear_tamano(total),
                dir.display()
            ));
            if modelos.is_empty() {
                lista_mod.append(&secundario("No tienes modelos .gguf descargados todavía."));
                return;
            }
            for m in modelos {
                let f = GBox::new(Orientation::Horizontal, 8);
                let l = texto(&format!(
                    "{} ({}{})",
                    m.nombre,
                    ia_local::formatear_tamano(m.bytes),
                    if m.parcial { " · parcial" } else { "" }
                ));
                l.set_hexpand(true);
                let btn_del = Button::with_label("Eliminar");
                let nom = m.nombre.clone();
                let est = est_mod.clone();
                let dir_del = dir.clone();
                let lbox = lista_mod.clone();
                let f_row = f.clone();
                btn_del.connect_clicked(move |_| {
                    match ia_local::eliminar_modelo_local(&dir_del, &nom) {
                        Ok(()) => {
                            est.set_label(&format!("Eliminado: {nom}"));
                            lbox.remove(&f_row);
                        }
                        Err(e) => est.set_label(&e),
                    }
                });
                f.append(&l);
                f.append(&btn_del);
                lista_mod.append(&f);
            }
        }
    });
    {
        let r = refrescar.clone();
        btn_ref.connect_clicked(move |_| r());
    }
    refrescar();
    cont.append(&card_mod);

    let card_lanz = GBox::new(Orientation::Vertical, 6);
    card_lanz.add_css_class("gea-card");
    let tit_lanz = texto("Lanzadores comunitarios");
    tit_lanz.add_css_class("gea-card-title");
    card_lanz.append(&tit_lanz);
    for l in ia_local::lanzadores_curados() {
        let fila = GBox::new(Orientation::Horizontal, 8);
        let info = texto(&format!("{} ({})\n{}", l.nombre, l.licencia, l.descripcion));
        info.set_hexpand(true);
        fila.append(&info);
        if let Some(fid) = l.flatpak_id {
            let url_fh = format!("https://flathub.org/apps/{fid}");
            fila.append(&gtk4::LinkButton::with_label(&url_fh, "Flathub"));
        }
        fila.append(&gtk4::LinkButton::with_label(&l.url, "Proyecto"));
        card_lanz.append(&fila);
    }
    cont.append(&card_lanz);
    cont
}
