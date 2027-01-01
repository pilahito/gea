//! Widget nativo GTK4 para la biblioteca y el catálogo, con trabajo de red fuera del hilo GTK.
use gea::{biblioteca, explorador, galeria, idioma::tr, instalar};
use gtk4::{
    glib, prelude::*, Box as GBox, Button, CheckButton, DropDown, Entry, FlowBox, Label,
    Orientation, ScrolledWindow,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

fn texto(t: &str) -> Label {
    Label::builder().label(t).xalign(0.).wrap(true).build()
}
fn secundario(t: &str) -> Label {
    let l = texto(t);
    l.add_css_class("dim-label");
    l
}
fn boton(t: &str) -> Button {
    Button::with_label(t)
}
fn pagina(t: &str, subtitulo: &str) -> GBox {
    let p = GBox::new(Orientation::Vertical, 14);
    p.set_margin_top(24);
    p.set_margin_bottom(18);
    p.set_margin_start(24);
    p.set_margin_end(24);
    let titulo = texto(t);
    titulo.add_css_class("gea-page-title");
    p.append(&titulo);
    p.append(&secundario(subtitulo));
    p
}
fn grilla() -> FlowBox {
    let g = FlowBox::new();
    g.set_selection_mode(gtk4::SelectionMode::None);
    g.set_homogeneous(true);
    g.set_min_children_per_line(2);
    g.set_max_children_per_line(2);
    g.set_column_spacing(14);
    g.set_row_spacing(14);
    g.set_valign(gtk4::Align::Start);
    g
}
fn desplazar(g: &impl IsA<gtk4::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder()
        .child(g)
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build()
}
fn caja_tarjeta() -> GBox {
    let c = GBox::new(Orientation::Vertical, 9);
    c.add_css_class("gea-card");
    c.set_hexpand(true);
    c
}
fn cabecera(c: &GBox, icono: &str, nombre: &str, detalle: &str) {
    let r = GBox::new(Orientation::Horizontal, 12);
    let i = gtk4::Image::from_icon_name(icono);
    i.set_pixel_size(28);
    i.add_css_class("gea-card-icon");
    r.append(&i);
    let caja = GBox::new(Orientation::Vertical, 3);
    caja.set_hexpand(true);
    let nombre = texto(nombre);
    nombre.add_css_class("gea-card-title");
    nombre.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    nombre.set_wrap(false);
    caja.append(&nombre);
    caja.append(&secundario(detalle));
    r.append(&caja);
    c.append(&r);
}
fn limpiar(g: &FlowBox) {
    while let Some(h) = g.first_child() {
        g.remove(&h);
    }
}
fn limpiar_box(b: &GBox) {
    while let Some(h) = b.first_child() {
        b.remove(&h);
    }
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
fn config() -> Result<PathBuf, String> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("No se conoce el directorio de configuración".into())
}
fn mensaje(padre: &Button, titulo: &str, detalle: &str) {
    let d = gtk4::MessageDialog::builder()
        .modal(true)
        .text(titulo)
        .secondary_text(detalle)
        .buttons(gtk4::ButtonsType::Close)
        .build();
    if let Some(w) = padre.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.connect_response(|d, _| d.close());
    d.present();
}

/// El flujo exige selección de rutas, lectura del plan y una aceptación explícita. Nada de sudo.
fn plan_dialog(boton: &Button, e: &biblioteca::Entrada) {
    let origen = match galeria::repo(e) {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "No se puede analizar", &x);
            return;
        }
    };
    if gea::componentes::es_chezmoi(&origen) {
        mensaje(boton, "Plantillas Chezmoi", "Este repositorio es código fuente de Chezmoi, no una configuración lista. Analízalo y materializa sus plantillas por separado antes de copiar. Gea no ejecutará scripts automáticamente.");
        return;
    }
    let destino = match config() {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "No se puede analizar", &x);
            return;
        }
    };
    let mut plan = match instalar::planificar(&origen, &destino).or_else(|e| {
        gea::complementos::datos_usuario()
            .and_then(|d| gea::complementos::planificar(&origen, &d))
            .map_err(|x| format!("{e}. {x}"))
    }) {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "Perfil no reconocido", &x);
            return;
        }
    };
    let d = gtk4::Window::builder()
        .title(format!("{} · {}", tr("plan.titulo_prefix"), e.nombre))
        .modal(true)
        .default_width(740)
        .default_height(640)
        .build();
    d.add_css_class("gea-modal");
    let header = gtk4::HeaderBar::new();
    header.add_css_class("gea-modal-header");
    header.set_show_title_buttons(true);
    d.set_titlebar(Some(&header));
    if let Some(w) = boton.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }

    let raiz_dlg = GBox::new(Orientation::Vertical, 0);
    let btn_sel_todo = Button::with_label(tr("plan.sel_todo"));
    let btn_cancelar = Button::with_label(tr("plan.cancelar"));
    let aplicar = Button::with_label(tr("plan.aplicar_sel"));
    aplicar.add_css_class("suggested-action");
    aplicar.set_sensitive(false);
    let btn_cerrar = Button::with_label(tr("comun.cerrar"));
    btn_cerrar.set_visible(false);

    let contenido = GBox::new(Orientation::Vertical, 12);
    contenido.set_margin_top(18);
    contenido.set_margin_bottom(14);
    contenido.set_margin_start(20);
    contenido.set_margin_end(20);
    contenido.append(&texto(tr("plan.intro")));

    let faltantes: Vec<&'static str> = plan
        .sesiones_faltan
        .iter()
        .chain(plan.motores_faltan.iter())
        .copied()
        .collect();
    // Única caja de advertencia (evita banners naranjas duplicados).
    let banner_aviso = texto("");
    banner_aviso.add_css_class("gea-banner-warn");
    banner_aviso.set_visible(false);
    contenido.append(&banner_aviso);
    let avisos_async: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let avisos_sel: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let faltantes_vec: Vec<String> = faltantes.iter().map(|s| (*s).to_string()).collect();
    let refrescar_banner: Rc<dyn Fn()> = Rc::new({
        let b = banner_aviso.clone();
        let a_async = avisos_async.clone();
        let a_sel = avisos_sel.clone();
        let falt = faltantes_vec.clone();
        move || {
            let mut lineas = Vec::new();
            if !falt.is_empty() {
                lineas.push(format!("• {}: {}", tr("plan.aviso_deps"), falt.join(", ")));
            }
            for s in a_sel.borrow().iter() {
                lineas.push(format!("• {s}"));
            }
            for s in a_async.borrow().iter() {
                lineas.push(format!("• {s}"));
            }
            if lineas.is_empty() {
                b.set_visible(false);
                b.set_label("");
            } else {
                b.set_label(&lineas.join("\n"));
                b.set_visible(true);
            }
        }
    });

    let cab_sel = GBox::new(Orientation::Horizontal, 10);
    let maestro_todo = CheckButton::with_label(tr("plan.sel_todo"));
    maestro_todo.set_hexpand(true);
    let contador_lbl = secundario("");
    cab_sel.append(&maestro_todo);
    cab_sel.append(&contador_lbl);
    contenido.append(&cab_sel);

    let mut opciones: Vec<(PathBuf, String, bool, CheckButton)> = vec![];
    if !plan.pasos.is_empty() {
        let grp_rec = GBox::new(Orientation::Vertical, 6);
        grp_rec.add_css_class("gea-card");
        let t_rec = texto(tr("plan.grupo_rec"));
        t_rec.add_css_class("gea-card-title");
        grp_rec.append(&t_rec);
        for p in &plan.pasos {
            let n = p
                .destino
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let es_bin = p
                .destino
                .parent()
                .is_some_and(instalar::es_destino_local_bin);
            let etiqueta_item = if es_bin {
                format!("bin/{n} → {}", p.destino.display())
            } else {
                format!("{n} → {}", p.destino.display())
            };
            let fila_op = GBox::new(Orientation::Horizontal, 8);
            let c = CheckButton::with_label(&etiqueta_item);
            c.set_hexpand(true);
            c.set_active(instalar::seleccionado_por_defecto(&n, &faltantes));
            fila_op.append(&c);
            if instalar::es_carpeta_sensible(&n) {
                let badge_s = gtk4::Label::new(Some(tr("plan.sensible")));
                badge_s.add_css_class("gea-badge-warn");
                fila_op.append(&badge_s);
            }
            let badge = gtk4::Label::new(Some(if p.reemplaza {
                tr("plan.reemplaza")
            } else {
                tr("plan.nuevo")
            }));
            badge.add_css_class("gea-pill");
            fila_op.append(&badge);
            grp_rec.append(&fila_op);
            opciones.push((p.destino.clone(), n, p.reemplaza, c));
        }
        contenido.append(&grp_rec);
    }
    if !plan.dudosas.is_empty() {
        let grp_dud = GBox::new(Orientation::Vertical, 6);
        grp_dud.add_css_class("gea-card");
        let t_dud = texto(tr("plan.grupo_dud"));
        t_dud.add_css_class("gea-card-title");
        grp_dud.append(&t_dud);
        for n in &plan.dudosas {
            let dest_n = if n == "bin" {
                instalar::dir_local_bin_para(&destino)
            } else {
                destino.join(n)
            };
            let reemplaza =
                n != "bin" && n != "config" && std::fs::symlink_metadata(&dest_n).is_ok();
            let fila_op = GBox::new(Orientation::Horizontal, 8);
            let c = CheckButton::with_label(&format!("{n} → {}", dest_n.display()));
            c.set_hexpand(true);
            c.set_active(false);
            fila_op.append(&c);
            if instalar::es_carpeta_sensible(n) {
                let badge_s = gtk4::Label::new(Some(tr("plan.sensible")));
                badge_s.add_css_class("gea-badge-warn");
                fila_op.append(&badge_s);
            }
            let badge = gtk4::Label::new(Some(if reemplaza {
                tr("plan.reemplaza")
            } else {
                tr("plan.nuevo")
            }));
            badge.add_css_class("gea-pill");
            fila_op.append(&badge);
            grp_dud.append(&fila_op);
            opciones.push((dest_n, n.clone(), reemplaza, c));
        }
        contenido.append(&grp_dud);
    }
    if !plan.de_sistema.is_empty() {
        let l_sis = secundario(&format!(
            "{}: {}",
            tr("plan.fuera_sistema"),
            plan.de_sistema.join(", ")
        ));
        contenido.append(&l_sis);
    }

    let acepta = CheckButton::with_label(tr("plan.acepta"));
    contenido.append(&acepta);
    let dudas = plan.dudosas.clone();
    instalar::incluir(&mut plan, &dudas, &destino);

    // Análisis asíncrono de binarios/fuentes y servicios de interfaz solapados (no bloquea GTK4).
    let deps_box = GBox::new(Orientation::Vertical, 4);
    deps_box.append(&secundario(tr("plan.analizando")));
    contenido.append(&deps_box);
    let servicios_checks: Rc<RefCell<Vec<(String, CheckButton)>>> =
        Rc::new(RefCell::new(Vec::new()));
    let sustitutos: Vec<String> = plan
        .pasos
        .iter()
        .filter_map(|p| p.destino.file_name().and_then(|n| n.to_str()))
        .map(String::from)
        .chain(plan.motores.iter().map(|m| m.nombre.to_string()))
        .collect();
    {
        let origen_dep = origen.clone();
        let deps_ui = deps_box.clone();
        let srv_ui = servicios_checks.clone();
        let a_async = avisos_async.clone();
        let ref_banner = refrescar_banner.clone();
        fondo(
            move || {
                let deps = gea::dependencias::analizar_repo(&origen_dep);
                let conf = gea::servicios::detectar_conflictos_actuales(&sustitutos);
                (deps, conf)
            },
            move |(deps, conflictos)| {
                limpiar_box(&deps_ui);
                let mut nuevos_avisos = Vec::new();
                if !deps.binarios_faltan.is_empty() {
                    let msg = match &deps.comando_sugerido {
                        Some(cmd) => format!(
                            "{}: {} · {}: {cmd}",
                            tr("plan.aviso_bin"),
                            deps.binarios_faltan.join(", "),
                            tr("plan.sugerido")
                        ),
                        None => format!(
                            "{}: {}",
                            tr("plan.aviso_bin"),
                            deps.binarios_faltan.join(", ")
                        ),
                    };
                    nuevos_avisos.push(msg);
                }
                if !deps.fuentes_faltan.is_empty() {
                    nuevos_avisos.push(format!(
                        "{}: {}",
                        tr("plan.aviso_fuentes"),
                        deps.fuentes_faltan.join(", ")
                    ));
                }
                *a_async.borrow_mut() = nuevos_avisos;
                ref_banner();
                if deps.todo_listo() && conflictos.is_empty() {
                    deps_ui.append(&secundario(tr("plan.sin_conflictos")));
                }
                if !conflictos.is_empty() {
                    deps_ui.append(&texto("Servicios solapados detectados (se restaurarán si reviertes con rollback/panic):"));
                    let mut lista_srv = srv_ui.borrow_mut();
                    for c in conflictos {
                        let cb = CheckButton::with_label(&format!(
                            "Detener {} ({}) — sustituido por {}",
                            c.nombre,
                            c.categoria.etiqueta(),
                            c.sustituto
                        ));
                        cb.set_active(false);
                        deps_ui.append(&cb);
                        lista_srv.push((c.nombre, cb));
                    }
                }
            },
        );
    }

    let estado = secundario("");
    contenido.append(&estado);

    let barra_inf = GBox::new(Orientation::Horizontal, 8);
    barra_inf.set_margin_top(10);
    barra_inf.set_margin_bottom(14);
    barra_inf.set_margin_start(20);
    barra_inf.set_margin_end(20);
    let espaciador = GBox::new(Orientation::Horizontal, 0);
    espaciador.set_hexpand(true);
    barra_inf.append(&btn_sel_todo);
    barra_inf.append(&espaciador);
    barra_inf.append(&btn_cerrar);
    barra_inf.append(&btn_cancelar);
    barra_inf.append(&aplicar);

    raiz_dlg.append(&desplazar(&contenido));
    raiz_dlg.append(&gtk4::Separator::new(Orientation::Horizontal));
    raiz_dlg.append(&barra_inf);
    d.set_child(Some(&raiz_dlg));

    let opciones = Rc::new(opciones);
    let sincronizando = Rc::new(Cell::new(false));
    let validar: Rc<dyn Fn()> = Rc::new({
        let a = aplicar.clone();
        let acepta = acepta.clone();
        let o = opciones.clone();
        let m = maestro_todo.clone();
        let b_todo = btn_sel_todo.clone();
        let cnt = contador_lbl.clone();
        let est = estado.clone();
        let sync = sincronizando.clone();
        let a_sel = avisos_sel.clone();
        let ref_banner = refrescar_banner.clone();
        move || {
            let seleccion: Vec<(String, bool)> = o
                .iter()
                .filter(|(_, _, _, c)| c.is_active())
                .map(|(_, n, r, _)| (n.clone(), *r))
                .collect();
            let total = o.len();
            let n_sel = seleccion.len();
            let todos = total > 0 && n_sel == total;
            let parcial = n_sel > 0 && n_sel < total;

            sync.set(true);
            m.set_active(todos);
            m.set_inconsistent(parcial);
            sync.set(false);
            b_todo.set_label(if todos {
                tr("plan.desmarcar_todo")
            } else {
                tr("plan.sel_todo")
            });
            b_todo.set_sensitive(total > 0);
            m.set_sensitive(total > 0);

            let res =
                instalar::evaluar_aplicacion(&seleccion, total, acepta.is_active(), &faltantes);
            cnt.set_label(&res.resumen);
            a.set_sensitive(res.puede_aplicar);
            if let Some(motivo) = &res.motivo {
                a.set_tooltip_text(Some(motivo));
                est.set_label(&format!("{motivo} {}", tr("plan.no_symlinks")));
            } else {
                a.set_tooltip_text(Some(tr("plan.listo_tip")));
                est.set_label(tr("plan.listo_est"));
            }
            let mut avisos = Vec::new();
            if !res.deps_en_seleccion.is_empty() {
                avisos.push(format!(
                    "{}: {}",
                    tr("plan.aviso_deps_sel"),
                    res.deps_en_seleccion.join(", ")
                ));
            }
            let sensibles: Vec<String> = seleccion
                .iter()
                .filter(|(n, _)| instalar::es_carpeta_sensible(n))
                .map(|(n, _)| n.clone())
                .collect();
            if !sensibles.is_empty() {
                avisos.push(format!(
                    "{}: {}",
                    tr("plan.aviso_sensibles"),
                    sensibles.join(", ")
                ));
            }
            *a_sel.borrow_mut() = avisos;
            ref_banner();
        }
    });
    let alternar_todo: Rc<dyn Fn(bool)> = Rc::new({
        let o = opciones.clone();
        let sync = sincronizando.clone();
        let v = validar.clone();
        move |marcar: bool| {
            sync.set(true);
            for (_, _, _, c) in o.iter() {
                c.set_active(marcar);
            }
            sync.set(false);
            v();
        }
    });
    {
        let sync = sincronizando.clone();
        let alt = alternar_todo.clone();
        maestro_todo.connect_toggled(move |m| {
            if sync.get() {
                return;
            }
            alt(m.is_active());
        });
    }
    for (_, _, _, c) in opciones.iter() {
        let v = validar.clone();
        let sync = sincronizando.clone();
        c.connect_toggled(move |_| {
            if !sync.get() {
                v();
            }
        });
    }
    {
        let v = validar.clone();
        acepta.connect_toggled(move |_| v());
    }
    validar();
    // La cancelación no toca archivos. Recalcular y comparar el plan tras la revisión.
    let confirmado = Rc::new(Cell::new(false));
    let plan = Rc::new(RefCell::new(Some(plan)));
    {
        let o = opciones.clone();
        let conf = confirmado.clone();
        let alt = alternar_todo.clone();
        btn_sel_todo.connect_clicked(move |_| {
            if !conf.get() {
                let todos = !o.is_empty() && o.iter().all(|(_, _, _, c)| c.is_active());
                alt(!todos);
            }
        });
    }
    {
        let d_c = d.clone();
        let conf = confirmado.clone();
        btn_cancelar.connect_clicked(move |_| {
            if !conf.get() {
                d_c.close();
            }
        });
    }
    {
        let d_c = d.clone();
        btn_cerrar.connect_clicked(move |_| d_c.close());
    }
    {
        let d_a = d.clone();
        let o = opciones.clone();
        let acepta = acepta.clone();
        let validar = validar.clone();
        let plan = plan.clone();
        let confirmado = confirmado.clone();
        let btn_sel_todo = btn_sel_todo.clone();
        let btn_cancelar = btn_cancelar.clone();
        let btn_cerrar = btn_cerrar.clone();
        let maestro_todo = maestro_todo.clone();
        let estado2 = estado.clone();
        let servicios_checks = servicios_checks.clone();
        aplicar.connect_clicked(move |btn_ap| {
            if confirmado.get() {
                return;
            }
            if !acepta.is_active() {
                validar();
                return;
            }
            let elegidas: Vec<PathBuf> = o
                .iter()
                .filter(|(_, _, _, c)| c.is_active())
                .map(|(dest, _, _, _)| dest.clone())
                .collect();
            if elegidas.is_empty() {
                validar();
                return;
            }
            let Some(mut plan) = plan.borrow_mut().take() else {
                return;
            };
            plan.pasos.retain(|p| {
                elegidas.iter().any(|dest| {
                    p.destino == *dest
                        || (dest.file_name().is_some_and(|n| n == "bin")
                            && p.destino.parent().is_some_and(instalar::es_destino_local_bin))
                })
            });
            let base = match biblioteca::ruta_datos().parent() {
                Some(p) => p.to_path_buf(),
                None => return,
            };
            let sello = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let repo = origen.clone();
            let aviso_externo = estado2.clone();
            let copia_id = format!("perfil-{sello}");
            let copia = base.join("copias").join(&copia_id);
            let plat = plan
                .plataformas
                .first()
                .map(|p| p.nombre.to_string())
                .unwrap_or_else(|| "desconocida".into());
            let destino_cfg = config().ok();
            confirmado.set(true);
            btn_ap.set_sensitive(false);
            btn_sel_todo.set_sensitive(false);
            btn_cancelar.set_sensitive(false);
            maestro_todo.set_sensitive(false);
            d_a.set_deletable(false);
            estado2.set_label(tr("plan.preparando"));
            for (_, _, _, c) in o.iter() {
                c.set_sensitive(false);
            }
            acepta.set_sensitive(false);
            let d = d_a.clone();
            let estado = estado2.clone();
            let btn_can = btn_cancelar.clone();
            let btn_cer = btn_cerrar.clone();
            let servicios_a_detener: Vec<String> = servicios_checks
                .borrow()
                .iter()
                .filter(|(_, cb)| cb.is_active())
                .map(|(n, _)| n.clone())
                .collect();
            fondo(
                move || -> Result<(PathBuf, Option<String>, Vec<String>, u64), String> {
                    let sys = gea::sistema::cargar();
                    if sys.pausa_juegos && gea::juego::hay_juego() {
                        return Err(
                            "Hay un juego abierto o no se pudo comprobar. No se cambió nada.".into(),
                        );
                    }
                    let detenidos = if servicios_a_detener.is_empty() {
                        Vec::new()
                    } else {
                        gea::servicios::detener_servicios(&servicios_a_detener)
                    };
                    let dir_hw = gea::hardware::dir_hardware();
                    let (copia_creada, avisos) = if sys.proteger_hardware {
                        if let Some(cfg) = &destino_cfg {
                            let _ = gea::hardware::capturar_hardware(cfg, &dir_hw, false);
                        }
                        gea::capa_personal::aplicar(&repo, &mut plan, &copia, Some(&dir_hw))?
                    } else {
                        gea::capa_personal::aplicar(&repo, &mut plan, &copia, None)?
                    };
                    let aviso_rb = if let Some(cfg) = &destino_cfg {
                        gea::rollback::iniciar_transaccion_con_servicios(
                            &copia_id,
                            &plat,
                            cfg,
                            sys.rollback_segundos,
                            &detenidos,
                        )
                        .err()
                    } else {
                        None
                    };
                    Ok((copia_creada, aviso_rb, avisos, sys.rollback_segundos))
                },
                move |r| {
                    d.set_deletable(true);
                    btn_can.set_visible(false);
                    match r {
                        Ok((p, aviso_rb, avisos, segundos_rb)) => {
                            for a in &avisos {
                                aviso_externo.set_label(a);
                            }
                            if let Some(aviso) = aviso_rb {
                                estado.set_label(&format!(
                                    "Aplicado. Copia: {}. No se pudo activar auto-rollback: {aviso}",
                                    p.display()
                                ));
                                btn_cer.set_visible(true);
                            } else {
                                let padre = d.transient_for();
                                d.close();
                                mostrar_cuenta_atras_rollback(padre, p, segundos_rb);
                            }
                        }
                        Err(e) => {
                            estado.set_label(&format!("No se completó: {e}"));
                            btn_cer.set_visible(true);
                        }
                    }
                },
            );
        });
    }
    d.present();
}

/// Diálogo flotante no modal para la «Vista previa» en vivo (demo temporal con auto-rollback).
/// Permite usar el escritorio libremente y añadir tiempo (`+30 s`) antes de decidir.
pub fn mostrar_control_demo_en_vivo(
    padre: Option<gtk4::Window>,
    demo: gea::preview::EstadoDemo,
    aviso_inicial: Option<String>,
) {
    mostrar_control_demo_con_accion(padre, demo, aviso_inicial, None);
}

pub fn mostrar_control_demo_con_accion(
    padre: Option<gtk4::Window>,
    demo: gea::preview::EstadoDemo,
    aviso_inicial: Option<String>,
    on_confirm: Option<Box<dyn Fn()>>,
) {
    use gea::idioma::tr;
    let d = gtk4::Window::builder()
        .title(format!("{} · {}", tr("demo.titulo"), demo.nombre))
        .modal(false)
        .decorated(false)
        .resizable(false)
        .default_width(560)
        .build();
    d.add_css_class("gea-demo-pill");
    if let Some(w) = padre.as_ref() {
        d.set_transient_for(Some(w));
    }

    let c = GBox::new(Orientation::Vertical, 8);
    c.set_margin_top(12);
    c.set_margin_bottom(12);
    c.set_margin_start(18);
    c.set_margin_end(18);

    let restantes = Rc::new(Cell::new(demo.duracion_seg));
    let total_max = Rc::new(Cell::new(demo.duracion_seg.max(1) as f64));
    let fila_top = GBox::new(Orientation::Horizontal, 10);
    let contador = texto(&format!(
        "{} {} · {} {}s",
        tr("demo.titulo"),
        demo.compositor,
        tr("demo.quedan"),
        restantes.get()
    ));
    contador.set_hexpand(true);
    let extender = Button::with_label(tr("demo.extender"));
    extender.add_css_class("gea-pill");
    let salir = Button::with_label(tr("demo.salir"));
    salir.add_css_class("destructive-action");
    let confirmar = Button::with_label(tr("demo.confirmar"));
    confirmar.add_css_class("gea-cta");
    let btn_cerrar = Button::with_label(tr("comun.cerrar"));
    btn_cerrar.set_visible(false);
    fila_top.append(&contador);
    fila_top.append(&extender);
    fila_top.append(&salir);
    fila_top.append(&confirmar);
    fila_top.append(&btn_cerrar);

    let barra = gtk4::ProgressBar::new();
    barra.set_fraction(1.0);
    barra.add_css_class("gea-demo-bar");
    let aviso_ext = secundario("");
    aviso_ext.set_visible(false);
    c.append(&fila_top);
    c.append(&barra);
    c.append(&aviso_ext);
    if let Some(aviso) = aviso_inicial {
        let l = texto(&format!("Aviso IPC/guardián: {aviso}"));
        l.add_css_class("gea-banner-warn");
        c.append(&l);
    }
    d.set_child(Some(&c));

    let resuelto = Rc::new(Cell::new(false));
    let r_t = resuelto.clone();
    let rest_t = restantes.clone();
    let total_t = total_max.clone();
    let cont_t = contador.clone();
    let barra_t = barra.clone();
    let ext_t = extender.clone();
    let sal_t = salir.clone();
    let conf_t = confirmar.clone();
    let cer_t = btn_cerrar.clone();
    let comp_nom = demo.compositor.clone();
    glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
        if r_t.get() {
            return glib::ControlFlow::Break;
        }
        let n = rest_t.get().saturating_sub(1);
        rest_t.set(n);
        barra_t.set_fraction(((n as f64) / total_t.get()).clamp(0.0, 1.0));
        if n == 0 {
            r_t.set(true);
            ext_t.set_sensitive(false);
            sal_t.set_sensitive(false);
            conf_t.set_sensitive(false);
            cont_t.set_label(gea::preview::AVISO_TIEMPO_AGOTADO);
            let c_done = cont_t.clone();
            let cer_done = cer_t.clone();
            fondo(gea::preview::revertir_demo, move |res| match res {
                Ok(()) => {
                    c_done.set_label(gea::preview::AVISO_TIEMPO_AGOTADO);
                    cer_done.set_visible(true);
                }
                Err(e) => {
                    c_done.set_label(&format!(
                        "{} Error al revertir: {e}",
                        gea::preview::AVISO_TIEMPO_AGOTADO
                    ));
                    cer_done.set_visible(true);
                }
            });
            return glib::ControlFlow::Break;
        }
        cont_t.set_label(&format!(
            "{} {comp_nom} · {} {n}s",
            tr("demo.titulo"),
            tr("demo.quedan")
        ));
        glib::ControlFlow::Continue
    });

    {
        let d_c = d.clone();
        btn_cerrar.connect_clicked(move |_| d_c.close());
    }
    {
        let resuelto = resuelto.clone();
        let restantes = restantes.clone();
        let total_max = total_max.clone();
        let barra = barra.clone();
        let aviso_ext = aviso_ext.clone();
        let contador = contador.clone();
        extender.connect_clicked(move |_| {
            if resuelto.get() {
                return;
            }
            match gea::preview::extender_demo(30) {
                Ok(upd) => {
                    restantes.set(upd.duracion_seg);
                    if (upd.duracion_seg as f64) > total_max.get() {
                        total_max.set(upd.duracion_seg as f64);
                    }
                    barra.set_fraction(
                        ((upd.duracion_seg as f64) / total_max.get()).clamp(0.0, 1.0),
                    );
                    aviso_ext.set_label(tr("demo.extendida"));
                    aviso_ext.set_visible(true);
                    contador.set_label(&format!(
                        "{} {} · {} {}s",
                        tr("demo.titulo"),
                        upd.compositor,
                        tr("demo.quedan"),
                        upd.duracion_seg
                    ));
                }
                Err(e) => {
                    aviso_ext.set_label(&e);
                    aviso_ext.set_visible(true);
                }
            }
        });
    }
    let on_confirm = Rc::new(RefCell::new(on_confirm));
    {
        let resuelto = resuelto.clone();
        let ext = extender.clone();
        let sal = salir.clone();
        let conf = confirmar.clone();
        let cont = contador.clone();
        let cer = btn_cerrar.clone();
        let d_c = d.clone();
        let on_c = on_confirm.clone();
        confirmar.connect_clicked(move |_| {
            if resuelto.get() {
                return;
            }
            resuelto.set(true);
            ext.set_sensitive(false);
            sal.set_sensitive(false);
            conf.set_sensitive(false);
            if let Err(e) = gea::preview::confirmar_demo() {
                cont.set_label(&format!("No se pudo consolidar: {e}"));
                cer.set_visible(true);
                return;
            }
            if let Some(cb) = on_c.borrow_mut().take() {
                cb();
            }
            d_c.close();
        });
    }
    {
        let resuelto = resuelto.clone();
        let ext = extender.clone();
        let sal = salir.clone();
        let conf = confirmar.clone();
        let cont = contador.clone();
        let cer = btn_cerrar.clone();
        let d_c = d.clone();
        salir.connect_clicked(move |_| {
            if resuelto.get() {
                return;
            }
            resuelto.set(true);
            ext.set_sensitive(false);
            sal.set_sensitive(false);
            conf.set_sensitive(false);
            cont.set_label(tr("demo.saliendo"));
            let d_done = d_c.clone();
            let c_done = cont.clone();
            let cer_done = cer.clone();
            fondo(gea::preview::revertir_demo, move |res| match res {
                Ok(()) => d_done.close(),
                Err(e) => {
                    c_done.set_label(&format!("Error al restaurar: {e}"));
                    cer_done.set_visible(true);
                }
            });
        });
    }
    d.present();
}

/// Abre el proyecto en una ventana aislada, sin tocar el escritorio. Si el equipo no puede
/// (falta bubblewrap, otro compositor…), recurre a la demo temporal con vuelta atrás.
fn lanzar_vista_previa(boton: &Button, e: &biblioteca::Entrada, estado: Label) {
    if let Some(motivo) = gea::vista_aislada::impedimento() {
        estado.set_label(&format!("Vista aislada no disponible: {motivo}."));
        lanzar_demo_repo(boton, e, estado);
        return;
    }
    let repo = match galeria::repo(e) {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "Vista previa no disponible", &x);
            return;
        }
    };
    estado.set_label(&format!(
        "{} «{}»",
        gea::idioma::dos(
            "Abriendo en una ventana aparte:",
            "Opening in a separate window:"
        ),
        e.nombre
    ));
    boton.set_sensitive(false);
    let boton = boton.clone();
    let entrada = e.clone();
    fondo(
        move || gea::vista_aislada::abrir(&repo, None),
        move |res| {
            boton.set_sensitive(true);
            match res {
                Ok(vista) => {
                    estado.set_label(&format!("Vista previa de «{}» abierta.", entrada.nombre));
                    control_vista_previa(entrada, vista);
                }
                Err(err) => {
                    let t = gea::idioma::dos(
                        "No se pudo abrir la vista previa",
                        "Could not open the preview",
                    );
                    estado.set_label(&format!("{t}: {err}"));
                    mensaje(&boton, t, &err);
                }
            }
        },
    );
}

/// Ventanita que acompaña a la vista previa: avisos, «Aplicar…» y «Cerrar».
fn control_vista_previa(entrada: biblioteca::Entrada, vista: gea::vista_aislada::Vista) {
    let d = gtk4::Window::builder()
        .title(format!(
            "{} · {}",
            gea::idioma::tr("cat.vista_previa"),
            entrada.nombre
        ))
        .default_width(420)
        .resizable(false)
        .build();
    d.add_css_class("gea-modal");
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(18);
    c.set_margin_end(18);
    c.append(&texto(
        gea::idioma::dos("Es una sesión de prueba: tu escritorio no ha cambiado. Úsala con libertad y ciérrala cuando quieras.", "This is a test session: your desktop has not changed. Play with it and close it whenever you like."),
    ));
    for a in &vista.avisos {
        let l = texto(&format!("• {a}"));
        l.add_css_class("dim-label");
        c.append(&l);
    }
    let fila = GBox::new(Orientation::Horizontal, 8);
    let aplicar = boton(gea::idioma::dos("Aplicar…", "Apply…"));
    aplicar.add_css_class("suggested-action");
    let cerrar = boton(gea::idioma::dos("Cerrar", "Close"));
    fila.append(&aplicar);
    fila.append(&cerrar);
    c.append(&fila);
    d.set_child(Some(&c));

    let vista = Rc::new(vista);
    {
        let v = vista.clone();
        aplicar.connect_clicked(move |b| {
            v.cerrar();
            plan_dialog(b, &entrada);
        });
    }
    {
        let d = d.clone();
        cerrar.connect_clicked(move |_| d.close());
    }
    {
        let v = vista.clone();
        d.connect_close_request(move |_| {
            v.cerrar();
            gtk4::glib::Propagation::Proceed
        });
    }
    // Si se cierra la ventana de la demo, este control pasa a ofrecer solo «Aplicar» o «Cerrar».
    let titulo = d.downgrade();
    gtk4::glib::timeout_add_seconds_local(1, move || {
        let Some(w) = titulo.upgrade() else {
            return gtk4::glib::ControlFlow::Break;
        };
        if vista.activa() {
            return gtk4::glib::ControlFlow::Continue;
        }
        w.set_title(Some(gea::idioma::dos(
            "Vista previa terminada",
            "Preview closed",
        )));
        gtk4::glib::ControlFlow::Break
    });
    d.present();
}

/// Lanza una demo temporal en vivo para un repositorio ya descargado en Biblioteca.
fn lanzar_demo_repo(boton: &Button, e: &biblioteca::Entrada, estado: Label) {
    let origen = match galeria::repo(e) {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "Vista previa no disponible", &x);
            return;
        }
    };
    let destino = match config() {
        Ok(p) => p,
        Err(x) => {
            mensaje(boton, "Vista previa no disponible", &x);
            return;
        }
    };
    let Some(base) = biblioteca::ruta_datos().parent().map(|p| p.to_path_buf()) else {
        mensaje(
            boton,
            "Vista previa no disponible",
            "Ruta de datos inválida.",
        );
        return;
    };
    let copias_dir = base.join("copias");
    let nombre = e.nombre.clone();
    let padre = boton.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
    estado.set_label(&format!("Preparando vista previa en vivo de «{nombre}»…"));
    fondo(
        move || {
            let sys = gea::sistema::cargar();
            if sys.pausa_juegos && gea::juego::hay_juego() {
                return Err("Hay un juego abierto: demo pausada por seguridad.".into());
            }
            gea::preview::iniciar_demo_perfil(&origen, &destino, &copias_dir, &nombre, None)
        },
        move |res| match res {
            Ok((demo, aviso)) => {
                estado.set_label(&format!(
                    "Demo activa: {} ({} s)",
                    demo.nombre, demo.duracion_seg
                ));
                mostrar_control_demo_en_vivo(padre.clone(), demo, aviso);
            }
            Err(err) => {
                estado.set_label(&format!("No se pudo iniciar la demo: {err}"));
            }
        },
    );
}

/// Diálogo modal de confirmación con cuenta atrás configurable tras aplicar un cambio.
/// Si expira o el usuario pulsa «Revertir ahora», restaura la copia validando su SHA-256.
fn mostrar_cuenta_atras_rollback(padre: Option<gtk4::Window>, copia: PathBuf, segundos: u64) {
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("lib.mantener_titulo"))
        .modal(true)
        .deletable(false)
        .default_width(480)
        .build();
    if let Some(w) = padre.as_ref() {
        d.set_transient_for(Some(w));
    }
    let revertir = d.add_button(
        gea::idioma::tr("lib.revertir_btn"),
        gtk4::ResponseType::Reject,
    );
    revertir.add_css_class("destructive-action");
    let mantener = d.add_button(
        gea::idioma::tr("lib.mantener_btn"),
        gtk4::ResponseType::Accept,
    );
    mantener.add_css_class("suggested-action");

    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(18);
    c.set_margin_bottom(18);
    c.set_margin_start(20);
    c.set_margin_end(20);
    let restantes = Rc::new(Cell::new(segundos));
    let contador = texto(&format!(
        "Quedan {} s antes de revertir automáticamente a tu configuración anterior.",
        restantes.get()
    ));
    let detalle = secundario(&format!(
        "Copia de seguridad: {}\nSi la sesión se bloquea, el guardián restaurará automáticamente o puedes ejecutar: gea panic",
        copia.display()
    ));
    c.append(&contador);
    c.append(&detalle);
    d.content_area().append(&c);

    let resuelto = Rc::new(Cell::new(false));
    let r_timer = resuelto.clone();
    let rest_timer = restantes.clone();
    let cont_timer = contador.clone();
    let d_timer = d.clone();
    let rev_timer = revertir.clone();
    let man_timer = mantener.clone();
    glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
        if r_timer.get() {
            return glib::ControlFlow::Break;
        }
        let n = rest_timer.get().saturating_sub(1);
        rest_timer.set(n);
        if n == 0 {
            r_timer.set(true);
            rev_timer.set_sensitive(false);
            man_timer.set_sensitive(false);
            cont_timer.set_label("Tiempo agotado. Revirtiendo a la copia anterior…");
            let d_done = d_timer.clone();
            let c_done = cont_timer.clone();
            fondo(gea::rollback::revertir_ahora, move |res| match res {
                Ok(_) => d_done.close(),
                Err(e) => {
                    c_done.set_label(&format!("No se pudo revertir: {e}"));
                    d_done.set_deletable(true);
                }
            });
            return glib::ControlFlow::Break;
        }
        cont_timer.set_label(&format!(
            "Quedan {n} s antes de revertir automáticamente a tu configuración anterior."
        ));
        glib::ControlFlow::Continue
    });

    d.connect_response(move |d, resp| {
        if resuelto.get() {
            return;
        }
        resuelto.set(true);
        revertir.set_sensitive(false);
        mantener.set_sensitive(false);
        if resp == gtk4::ResponseType::Accept {
            if let Err(e) = gea::rollback::confirmar_cambio() {
                contador.set_label(&format!("Error al confirmar: {e}"));
                d.set_deletable(true);
                return;
            }
            d.close();
        } else {
            contador.set_label("Revirtiendo a la copia anterior…");
            let d_done = d.clone();
            let c_done = contador.clone();
            fondo(gea::rollback::revertir_ahora, move |res| match res {
                Ok(_) => d_done.close(),
                Err(e) => {
                    c_done.set_label(&format!("No se pudo revertir: {e}"));
                    d_done.set_deletable(true);
                }
            });
        }
    });
    d.present();
}

/// Cómo probar, instalar y quitar un escritorio con instalador propio. Gea nunca lo ejecuta:
/// pide contraseña y cambia el sistema, así que lo lanza quien usa el equipo.
fn escritorio_completo_dialog(boton_padre: &Button, s: &gea::catalogo::Shell) {
    let dos = gea::idioma::dos;
    let d = gtk4::Window::builder()
        .title(&s.nombre)
        .modal(true)
        .default_width(620)
        .build();
    d.add_css_class("gea-modal");
    if let Some(w) = boton_padre
        .root()
        .and_then(|r| r.downcast::<gtk4::Window>().ok())
    {
        d.set_transient_for(Some(&w));
    }
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(18);
    c.set_margin_bottom(18);
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.append(&texto(&format!(
        "{} {}",
        s.nombre,
        dos(
            "es un escritorio completo, no un tema: se instala con su propio programa, en una terminal. Gea no puede enseñarlo en una ventana ni deshacerlo con «Revertir».",
            "is a full desktop, not a theme: it is installed by its own program, in a terminal. Gea cannot preview it in a window or undo it with «Revert».",
        )
    )));
    if !s.notas.is_empty() {
        let n = texto(&s.notas);
        n.add_css_class("dim-label");
        c.append(&n);
    }
    let orden = |titulo: &str, o: &str| {
        c.append(&texto(titulo));
        let f = GBox::new(Orientation::Horizontal, 6);
        let e = gtk4::Entry::builder()
            .text(o)
            .editable(false)
            .hexpand(true)
            .build();
        let b = boton(dos("Copiar", "Copy"));
        let o = o.to_string();
        b.connect_clicked(move |b| {
            b.clipboard().set_text(&o);
            b.set_label(dos("Copiado", "Copied"));
        });
        f.append(&e);
        f.append(&b);
        c.append(&f);
    };
    if let Some(p) = &s.probar {
        orden(
            dos(
                "1. Mirar qué cambiaría, sin tocar nada",
                "1. See what it would change, touching nothing",
            ),
            p,
        );
    }
    orden(
        dos(
            "2. Instalar (pide tu contraseña)",
            "2. Install (asks for your password)",
        ),
        &s.instalar,
    );
    if let Some(q) = &s.quitar {
        c.append(&texto(&format!(
            "{} {q}",
            dos("Para quitarlo:", "To remove it:")
        )));
    }
    let f = GBox::new(Orientation::Horizontal, 6);
    let abrir = boton(dos("Abrir proyecto", "Open project"));
    let url = gea::catalogo::a_candidato(s).url;
    abrir.connect_clicked(move |_| {
        let _ =
            gtk4::gio::AppInfo::launch_default_for_uri(&url, None::<&gtk4::gio::AppLaunchContext>);
    });
    let cerrar = boton(gea::idioma::tr("comun.cerrar"));
    let d2 = d.clone();
    cerrar.connect_clicked(move |_| d2.close());
    f.append(&abrir);
    f.append(&cerrar);
    c.append(&f);
    d.set_child(Some(&c));
    d.present();
}

fn descargar_en(b: &Button, url: String, estado: Label, fin: Rc<dyn Fn()>) {
    // Su instalador es la única vía: clonar el repositorio solo gastaría disco.
    if let Some(c) = gea::catalogo::completo_de_url(&gea::catalogo::cargar(), &url) {
        escritorio_completo_dialog(b, &c);
        return;
    }
    b.set_sensitive(false);
    estado.set_label("Descargando repositorio (sin ejecutar archivos)…");
    let b = b.clone();
    fondo(
        move || galeria::descargar(&url),
        move |r| {
            estado.set_label(&match r {
                Ok(e) => format!("{} guardado y descargado", e.nombre),
                Err(e) => format!("Descarga fallida: {e}"),
            });
            b.set_sensitive(true);
            fin();
        },
    );
}

/// Crea una cabecera visual 16:9 con placeholder limpio y carga la miniatura en segundo plano.
fn miniatura_16_9(
    clave: String,
    url_repo: String,
    preview_url: Option<String>,
    altura: i32,
) -> GBox {
    let marco = GBox::new(Orientation::Vertical, 0);
    marco.set_height_request(altura);
    marco.set_hexpand(true);
    marco.add_css_class("gea-preview-box");
    marco.set_valign(gtk4::Align::Center);
    let placeholder = gtk4::Image::from_icon_name("image-x-generic-symbolic");
    placeholder.set_pixel_size(32);
    placeholder.set_vexpand(true);
    placeholder.set_halign(gtk4::Align::Center);
    placeholder.set_valign(gtk4::Align::Center);
    placeholder.add_css_class("dim-label");
    marco.append(&placeholder);

    let dir_cache = gea::rutas::dir_cache();
    if let Some(hit) = gea::previews::buscar_en_cache(&dir_cache, &clave) {
        let pic = gtk4::Picture::for_filename(hit);
        pic.set_height_request(altura);
        pic.set_can_shrink(true);
        marco.remove(&placeholder);
        marco.append(&pic);
        return marco;
    }

    if url_repo.starts_with("https://")
        || preview_url
            .as_deref()
            .is_some_and(|u| u.starts_with("https://"))
    {
        let debil = marco.downgrade();
        fondo(
            move || {
                gea::previews::obtener_o_descargar(
                    &dir_cache,
                    &clave,
                    &url_repo,
                    preview_url.as_deref(),
                )
            },
            move |res| {
                if let (Some(ruta), Some(m)) = (res, debil.upgrade()) {
                    while let Some(h) = m.first_child() {
                        m.remove(&h);
                    }
                    let pic = gtk4::Picture::for_filename(ruta);
                    pic.set_height_request(altura);
                    pic.set_can_shrink(true);
                    m.append(&pic);
                }
            },
        );
    }
    marco
}

fn miniatura_local(ruta: Option<PathBuf>, altura: i32) -> GBox {
    let marco = GBox::new(Orientation::Vertical, 0);
    marco.set_height_request(altura);
    marco.set_hexpand(true);
    marco.add_css_class("gea-preview-box");
    if let Some(img) = ruta {
        let pic = gtk4::Picture::for_filename(img);
        pic.set_height_request(altura);
        pic.set_can_shrink(true);
        marco.append(&pic);
    } else {
        let ph = gtk4::Image::from_icon_name("image-x-generic-symbolic");
        ph.set_pixel_size(32);
        ph.set_vexpand(true);
        ph.set_halign(gtk4::Align::Center);
        ph.set_valign(gtk4::Align::Center);
        ph.add_css_class("dim-label");
        marco.append(&ph);
    }
    marco
}

fn tipo_capa_de_ficha(f: &explorador::Ficha) -> gea::capas::TipoCapa {
    let t = format!(
        "{} {}",
        f.candidato.nombre_completo, f.candidato.descripcion
    )
    .to_lowercase();
    if t.contains("cursor") {
        gea::capas::TipoCapa::Cursores
    } else if t.contains("icon") {
        gea::capas::TipoCapa::Iconos
    } else if t.contains("wallpaper") || t.contains("fondo") {
        gea::capas::TipoCapa::Fondo
    } else if t.contains("gtk") {
        gea::capas::TipoCapa::TemaGtk
    } else if t.contains("dock") || t.contains("waybar") || t.contains("polybar") {
        gea::capas::TipoCapa::Dock
    } else {
        gea::capas::TipoCapa::Widget
    }
}

type AccionVistaPrevia = Box<dyn Fn(&Button) + 'static>;

struct InfoVistaPrevia<'a> {
    titulo: &'a str,
    subtitulo: &'a str,
    descripcion: &'a str,
    url: &'a str,
    clave_preview: String,
    preview_url: Option<String>,
    accion_texto: Option<&'a str>,
    accion: Option<AccionVistaPrevia>,
}

fn vista_previa_dialog(b: &Button, info: InfoVistaPrevia<'_>) {
    let d = gtk4::Dialog::builder()
        .title(info.titulo)
        .modal(true)
        .default_width(640)
        .default_height(520)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    d.connect_response(|d, _| d.close());
    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(18);
    c.set_margin_end(18);
    c.append(&miniatura_16_9(
        info.clave_preview,
        info.url.to_string(),
        info.preview_url,
        240,
    ));
    let h = texto(info.titulo);
    h.add_css_class("gea-page-title");
    c.append(&h);
    c.append(&secundario(info.subtitulo));
    c.append(&texto(info.descripcion));
    let fila = GBox::new(Orientation::Horizontal, 8);
    if !info.url.is_empty() && info.url.starts_with("https://") {
        fila.append(&gtk4::LinkButton::with_label(info.url, "Abrir enlace"));
    }
    if let (Some(lbl), Some(cb)) = (info.accion_texto, info.accion) {
        let btn = boton(lbl);
        btn.add_css_class("suggested-action");
        btn.connect_clicked(move |b| cb(b));
        fila.append(&btn);
    }
    c.append(&fila);
    d.content_area().append(&desplazar(&c));
    d.present();
}

fn guardar_actual_dialog(b: &Button, refrescar: Rc<dyn Fn()>, estado: Label) {
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("lib.guardar_actual"))
        .modal(true)
        .default_width(460)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cancelar", gtk4::ResponseType::Cancel);
    let ok = d.add_button("Guardar", gtk4::ResponseType::Accept);
    ok.add_css_class("suggested-action");
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(18);
    c.set_margin_end(18);
    let nombre = Entry::builder()
        .placeholder_text("Nombre (p. ej. Mi escritorio hoy)")
        .build();
    let desc = Entry::builder()
        .placeholder_text("Descripción opcional")
        .build();
    let captura = CheckButton::with_label(gea::idioma::dos(
        "Guardar también el fondo de cada pantalla",
        "Also save the wallpaper of each screen",
    ));
    captura.set_active(true);
    c.append(&texto(
        "Guarda tu compositor, ajustes visuales de Gea y capas activas.",
    ));
    c.append(&nombre);
    c.append(&desc);
    c.append(&captura);
    d.content_area().append(&c);
    d.connect_response(move |d, r| {
        if r != gtk4::ResponseType::Accept {
            d.close();
            return;
        }
        let n = nombre.text().trim().to_string();
        let ds = desc.text().trim().to_string();
        let cap = captura.is_active();
        if n.is_empty() {
            estado.set_label("Escribe un nombre para guardar el escritorio.");
            return;
        }
        d.close();
        let est = estado.clone();
        let ref_fn = refrescar.clone();
        fondo(
            move || {
                let cfg = config()?;
                let capas_act = gea::capas::cargar_en(&gea::capas::ruta_capas())
                    .unwrap_or_default()
                    .capas
                    .into_iter()
                    .filter(|c| c.activa)
                    .map(|c| c.nombre)
                    .collect();
                gea::perfiles::guardar_actual_en(
                    &gea::perfiles::dir_perfiles(),
                    &cfg,
                    &gea::personalizacion::dir_personalizacion(),
                    &n,
                    &ds,
                    (capas_act, Vec::new()),
                    cap,
                )
            },
            move |res| {
                match res {
                    Ok((p, true)) => est.set_label(&format!(
                        "Escritorio guardado como «{}» (con sus fondos).",
                        p.nombre
                    )),
                    Ok((p, false)) => {
                        est.set_label(&format!("Escritorio guardado como «{}».", p.nombre))
                    }
                    Err(e) => est.set_label(&format!("No se pudo guardar: {e}")),
                }
                ref_fn();
            },
        );
    });
    d.present();
}

fn crear_perfil_dialog(b: &Button, refrescar: Rc<dyn Fn()>, estado: Label) {
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("lib.crear_perfil"))
        .modal(true)
        .default_width(480)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cancelar", gtk4::ResponseType::Cancel);
    let ok = d.add_button("Crear", gtk4::ResponseType::Accept);
    ok.add_css_class("suggested-action");
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(18);
    c.set_margin_end(18);
    let nombre = Entry::builder()
        .placeholder_text("Nombre del perfil")
        .build();
    let desc = Entry::builder().placeholder_text("Descripción").build();
    let comp = DropDown::from_strings(&["Hyprland", "Sway", "Niri", "Umbriel", "Otro"]);
    let fondo_in = Entry::builder()
        .placeholder_text("Ruta de fondo opcional")
        .build();
    let widgets_in = Entry::builder()
        .placeholder_text("Widgets separados por coma (ej. waybar, conky)")
        .build();
    c.append(&nombre);
    c.append(&desc);
    c.append(&comp);
    c.append(&fondo_in);
    c.append(&widgets_in);
    d.content_area().append(&c);
    d.connect_response(move |d, r| {
        if r != gtk4::ResponseType::Accept {
            d.close();
            return;
        }
        let n = nombre.text().trim().to_string();
        if n.is_empty() {
            estado.set_label("El perfil necesita un nombre.");
            return;
        }
        let compositor = ["Hyprland", "Sway", "Niri", "Umbriel", "Otro"]
            .get(comp.selected() as usize)
            .copied()
            .unwrap_or("Hyprland")
            .to_string();
        let fondo_opt = {
            let t = fondo_in.text().trim().to_string();
            (!t.is_empty()).then_some(t)
        };
        let widgets: Vec<String> = widgets_in
            .text()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let perfil = gea::perfiles::Perfil {
            id: String::new(),
            nombre: n,
            descripcion: desc.text().trim().to_string(),
            origen: gea::perfiles::OrigenPerfil::Creado,
            compositor,
            fondo: fondo_opt,
            fondos_monitor: Default::default(),
            ajustes: gea::personalizacion::cargar_ajustes(
                &gea::personalizacion::dir_personalizacion(),
            )
            .unwrap_or_default(),
            widgets,
            complementos: Vec::new(),
            activo: false,
            fecha_utc: String::new(),
        };
        d.close();
        match gea::perfiles::crear_perfil_en(&gea::perfiles::dir_perfiles(), perfil) {
            Ok(p) => estado.set_label(&format!("Perfil «{}» creado.", p.nombre)),
            Err(e) => estado.set_label(&format!("No se pudo crear: {e}")),
        }
        refrescar();
    });
    d.present();
}

fn editar_perfil_dialog(
    b: &Button,
    perfil: gea::perfiles::Perfil,
    refrescar: Rc<dyn Fn()>,
    estado: Label,
) {
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("lib.editar_perfil"))
        .modal(true)
        .default_width(480)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cancelar", gtk4::ResponseType::Cancel);
    let ok = d.add_button("Guardar cambios", gtk4::ResponseType::Accept);
    ok.add_css_class("suggested-action");
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(18);
    c.set_margin_end(18);
    let nombre = Entry::builder()
        .text(&perfil.nombre)
        .placeholder_text("Nombre del perfil")
        .build();
    let desc = Entry::builder()
        .text(&perfil.descripcion)
        .placeholder_text("Descripción")
        .build();
    let widgets_in = Entry::builder()
        .text(perfil.widgets.join(", "))
        .placeholder_text("Widgets separados por coma (ej. waybar, conky)")
        .build();
    let comp_in = Entry::builder()
        .text(perfil.complementos.join(", "))
        .placeholder_text("Complementos separados por coma (ej. iconos, cursores)")
        .build();
    c.append(&nombre);
    c.append(&desc);
    c.append(&widgets_in);
    c.append(&comp_in);
    d.content_area().append(&c);
    d.connect_response(move |d, r| {
        if r != gtk4::ResponseType::Accept {
            d.close();
            return;
        }
        let n = nombre.text().trim().to_string();
        if n.is_empty() {
            estado.set_label("El perfil necesita un nombre.");
            return;
        }
        let widgets: Vec<String> = widgets_in
            .text()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let complementos: Vec<String> = comp_in
            .text()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        d.close();
        match gea::perfiles::editar_perfil_en(
            &gea::perfiles::dir_perfiles(),
            &perfil.id,
            &n,
            desc.text().trim(),
            perfil.ajustes.clone(),
            widgets,
            complementos,
        ) {
            Ok(p) => estado.set_label(&format!("Perfil «{}» actualizado.", p.nombre)),
            Err(e) => estado.set_label(&format!("No se pudo editar: {e}")),
        }
        refrescar();
    });
    d.present();
}

pub fn biblioteca_ui() -> GBox {
    let p = pagina(
        gea::idioma::tr("lib.titulo"),
        gea::idioma::tr("lib.subtitulo"),
    );
    let controles = GBox::new(Orientation::Horizontal, 8);
    let buscar = Entry::builder()
        .placeholder_text(gea::idioma::tr("lib.buscar"))
        .hexpand(true)
        .build();
    let guardar_actual = boton(gea::idioma::tr("lib.guardar_actual"));
    guardar_actual.add_css_class("suggested-action");
    let crear_perfil = boton(gea::idioma::tr("lib.crear_perfil"));
    let buscar_upd = boton(gea::idioma::tr("lib.buscar_upd"));
    let actualizar = boton(gea::idioma::tr("lib.actualizar"));
    let restaurar = boton(gea::idioma::tr("lib.copias"));
    controles.append(&buscar);
    controles.append(&guardar_actual);
    controles.append(&crear_perfil);
    controles.append(&buscar_upd);
    controles.append(&actualizar);
    controles.append(&restaurar);
    p.append(&controles);

    let filtros = DropDown::from_strings(&[
        gea::idioma::tr("cat.todos"),
        gea::idioma::tr("lib.filtro_creaciones"),
        gea::idioma::tr("lib.filtro_descargados"),
        gea::idioma::tr("lib.filtro_favoritos"),
    ]);
    let fila_filtros = GBox::new(Orientation::Horizontal, 8);
    fila_filtros.append(&filtros);
    let estado = secundario("");
    estado.set_hexpand(true);
    fila_filtros.append(&estado);
    p.append(&fila_filtros);

    let capas_box = GBox::new(Orientation::Vertical, 6);
    capas_box.set_margin_top(6);
    capas_box.set_margin_bottom(6);
    let capas_exp = gtk4::Expander::new(Some(gea::idioma::tr("lib.capas_expander")));
    capas_exp.set_child(Some(&capas_box));
    p.append(&capas_exp);

    let ia_exp = gtk4::Expander::new(Some("IA local y lanzadores comunitarios"));
    let ia_cont = crate::ui_ia::seccion_biblioteca_ia_y_lanzadores();
    ia_cont.set_margin_top(6);
    ia_cont.set_margin_bottom(6);
    ia_exp.set_child(Some(&ia_cont));
    p.append(&ia_exp);

    let g = grilla();
    p.append(&desplazar(&g));
    type Refrescar = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
    let refrescar: Refrescar = Rc::new(RefCell::new(None));
    let pendientes_upd: Rc<RefCell<std::collections::HashMap<String, u64>>> =
        Rc::new(RefCell::new(std::collections::HashMap::new()));
    let r: Rc<dyn Fn()> = Rc::new({
        let g = g.clone();
        let capas_box = capas_box.clone();
        let estado = estado.clone();
        let buscar = buscar.clone();
        let filtros = filtros.clone();
        let debil = Rc::downgrade(&refrescar);
        let pendientes_upd = pendientes_upd.clone();
        move || {
            limpiar(&g);
            limpiar_box(&capas_box);
            let reg_capas = gea::capas::cargar_en(&gea::capas::ruta_capas()).unwrap_or_default();
            if reg_capas.capas.is_empty() {
                capas_box.append(&secundario("Sin capas independientes. Añade widgets o complementos desde Catálogo con «+ Capa»."));
            } else {
                for capa in reg_capas.capas {
                    let row = GBox::new(Orientation::Horizontal, 8);
                    let sw = gtk4::Switch::new();
                    sw.set_active(capa.activa);
                    sw.set_valign(gtk4::Align::Center);
                    let lbl = texto(&format!("{} · {}", capa.nombre, capa.tipo.etiqueta()));
                    lbl.set_hexpand(true);
                    let quitar = boton(gea::idioma::tr("lib.quitar"));
                    {
                        let id = capa.id.clone();
                        let nom = capa.nombre.clone();
                        let est = estado.clone();
                        sw.connect_state_set(move |_, _| {
                            match gea::capas::alternar_en(&gea::capas::ruta_capas(), &id) {
                                Ok(true) => {
                                    est.set_label(&format!("Capa «{nom}» activada."));
                                    let nom_chk = nom.clone();
                                    let est_chk = est.clone();
                                    fondo(
                                        move || {
                                            let tokens: Vec<String> = nom_chk
                                                .split(|c: char| !c.is_alphanumeric() && c != '-')
                                                .filter(|t| !t.is_empty())
                                                .map(String::from)
                                                .collect();
                                            gea::servicios::detectar_conflictos_actuales(&tokens)
                                        },
                                        move |conflictos| {
                                            if !conflictos.is_empty() {
                                                let lista: Vec<String> = conflictos
                                                    .into_iter()
                                                    .map(|c| {
                                                        format!(
                                                            "{} ({})",
                                                            c.nombre,
                                                            c.categoria.etiqueta()
                                                        )
                                                    })
                                                    .collect();
                                                est_chk.set_label(&format!(
                                                    "Capa activada · Aviso solapamiento con: {}",
                                                    lista.join(", ")
                                                ));
                                            }
                                        },
                                    );
                                }
                                Ok(false) => {
                                    est.set_label(&format!("Capa «{nom}» desactivada."));
                                }
                                Err(e) => est.set_label(&e),
                            }
                            glib::Propagation::Proceed
                        });
                    }
                    {
                        let id = capa.id.clone();
                        let est = estado.clone();
                        let debil2 = debil.clone();
                        quitar.connect_clicked(move |_| {
                            match gea::capas::quitar_en(&gea::capas::ruta_capas(), &id) {
                                Ok(()) => est.set_label("Capa quitada."),
                                Err(e) => est.set_label(&e),
                            }
                            if let Some(rf) = debil2.upgrade().and_then(|x| x.borrow().clone()) {
                                rf();
                            }
                        });
                    }
                    row.append(&sw);
                    row.append(&lbl);
                    row.append(&quitar);
                    capas_box.append(&row);
                }
            }
            let l = match biblioteca::cargar(&biblioteca::ruta_datos()) {
                Ok(l) => l,
                Err(e) => {
                    estado.set_label(&e);
                    return;
                }
            };
            let propios = gea::perfiles::listar_perfiles_en(&gea::perfiles::dir_perfiles());
            let filtro = buscar.text().to_lowercase();
            let modo = filtros.selected(); // 0 Todos, 1 Mis creaciones, 2 Descargados, 3 Favoritos
            let total_propios = propios.len();
            let total_lib = l.entradas.len();
            let descargadas = l.entradas.iter().filter(|e| galeria::descargado(e)).count();
            estado.set_label(&format!(
                "{total_propios} perfiles propios · {total_lib} guardados · {descargadas} descargados"
            ));

            let mut mostrados = 0usize;
            if matches!(modo, 0 | 1) {
                for perf in propios.into_iter().filter(|pf| {
                    format!("{} {} {}", pf.nombre, pf.descripcion, pf.compositor)
                        .to_lowercase()
                        .contains(&filtro)
                }) {
                    mostrados += 1;
                    let c = caja_tarjeta();
                    c.append(&miniatura_local(
                        gea::perfiles::ruta_preview(&gea::perfiles::dir_perfiles(), &perf.id),
                        130,
                    ));
                    let etiqueta_sub = if perf.activo {
                        format!("ACTIVO · {} · {}", perf.origen.etiqueta(), perf.compositor)
                    } else {
                        format!("{} · {}", perf.origen.etiqueta(), perf.compositor)
                    };
                    cabecera(
                        &c,
                        "preferences-desktop-display-symbolic",
                        &perf.nombre,
                        &etiqueta_sub,
                    );
                    if !perf.descripcion.is_empty() {
                        let dsc = texto(&perf.descripcion);
                        dsc.set_lines(2);
                        dsc.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                        c.append(&dsc);
                    }
                    let fila = GBox::new(Orientation::Horizontal, 6);
                    let btn_aplicar = boton(gea::idioma::tr("cat.aplicar"));
                    btn_aplicar.add_css_class("suggested-action");
                    {
                        let id = perf.id.clone();
                        let nom = perf.nombre.clone();
                        let comp = perf.compositor.clone();
                        let est = estado.clone();
                        let debil2 = debil.clone();
                        btn_aplicar.connect_clicked(move |b| {
                            let padre = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
                            let id = id.clone();
                            let nom = nom.clone();
                            let comp = comp.clone();
                            let est = est.clone();
                            let debil3 = debil2.clone();
                            fondo(
                                move || -> Result<(String, Option<PathBuf>, u64), String> {
                                    let sys = gea::sistema::cargar();
                                    if sys.pausa_juegos && gea::juego::hay_juego() {
                                        return Err(
                                            "Hay un juego abierto o no se pudo comprobar. No se cambió nada."
                                                .into(),
                                        );
                                    }
                                    let cfg = config()?;
                                    let dir_hw = gea::hardware::dir_hardware();
                                    let hw_opt = sys.proteger_hardware.then_some(dir_hw.as_path());
                                    let (perfil, copia) = gea::perfiles::aplicar_perfil_con_opciones_en(
                                        &gea::perfiles::dir_perfiles(),
                                        &id,
                                        &cfg,
                                        &gea::personalizacion::dir_personalizacion(),
                                        &biblioteca::ruta_datos().with_file_name("copias"),
                                        hw_opt,
                                    )?;
                                    if let Some(cp) = &copia {
                                        let _ = gea::fondos_perfil::anotar_previos(cp);
                                        if let Some(cid) = cp.file_name().and_then(|n| n.to_str()) {
                                            let _ = gea::rollback::iniciar_transaccion(
                                                cid,
                                                &comp,
                                                &cfg,
                                                sys.rollback_segundos,
                                            );
                                        }
                                    }
                                    let fondos = gea::perfiles::fondos_de(
                                        &gea::perfiles::dir_perfiles(),
                                        &perfil,
                                    );
                                    let avisos = if fondos.is_empty() {
                                        Vec::new()
                                    } else {
                                        gea::fondos_perfil::aplicar(&fondos)
                                    };
                                    let nom = if avisos.is_empty() {
                                        nom
                                    } else {
                                        format!("{nom} (fondo: {})", avisos.join("; "))
                                    };
                                    Ok((nom, copia, sys.rollback_segundos))
                                },
                                move |res| {
                                    match res {
                                        Ok((nom, Some(cp), seg)) => {
                                            est.set_label(&format!("Perfil «{nom}» aplicado."));
                                            mostrar_cuenta_atras_rollback(padre, cp, seg);
                                        }
                                        Ok((nom, None, _)) => est.set_label(&format!("Perfil «{nom}» aplicado.")),
                                        Err(e) => est.set_label(&format!("Error al aplicar perfil: {e}")),
                                    }
                                    if let Some(rf) = debil3.upgrade().and_then(|x| x.borrow().clone()) {
                                        rf();
                                    }
                                },
                            );
                        });
                    }
                    let btn_edit = boton(gea::idioma::tr("cat.editar"));
                    {
                        let perf_ed = perf.clone();
                        let est = estado.clone();
                        let debil2 = debil.clone();
                        btn_edit.connect_clicked(move |b| {
                            if let Some(rf) = debil2.upgrade().and_then(|x| x.borrow().clone()) {
                                editar_perfil_dialog(b, perf_ed.clone(), rf, est.clone());
                            }
                        });
                    }
                    let btn_dup = boton(gea::idioma::tr("cat.duplicar"));
                    {
                        let id = perf.id.clone();
                        let est = estado.clone();
                        let debil2 = debil.clone();
                        btn_dup.connect_clicked(move |_| {
                            match gea::perfiles::duplicar_perfil_en(
                                &gea::perfiles::dir_perfiles(),
                                &id,
                            ) {
                                Ok(np) => {
                                    est.set_label(&format!("Duplicado como «{}».", np.nombre))
                                }
                                Err(e) => est.set_label(&e),
                            }
                            if let Some(rf) = debil2.upgrade().and_then(|x| x.borrow().clone()) {
                                rf();
                            }
                        });
                    }
                    let btn_del = boton(gea::idioma::tr("cat.eliminar"));
                    {
                        let id = perf.id.clone();
                        let nom = perf.nombre.clone();
                        let est = estado.clone();
                        let debil2 = debil.clone();
                        btn_del.connect_clicked(move |b| {
                            let conf = gtk4::MessageDialog::builder()
                                .modal(true)
                                .message_type(gtk4::MessageType::Question)
                                .text(format!("¿Eliminar «{nom}»?"))
                                .buttons(gtk4::ButtonsType::YesNo)
                                .build();
                            if let Some(w) =
                                b.root().and_then(|r| r.downcast::<gtk4::Window>().ok())
                            {
                                conf.set_transient_for(Some(&w));
                            }
                            let id = id.clone();
                            let est = est.clone();
                            let debil3 = debil2.clone();
                            conf.connect_response(move |d, resp| {
                                d.close();
                                if resp == gtk4::ResponseType::Yes {
                                    if let Err(e) = gea::perfiles::eliminar_perfil_en(
                                        &gea::perfiles::dir_perfiles(),
                                        &id,
                                    ) {
                                        est.set_label(&e);
                                    }
                                    if let Some(rf) =
                                        debil3.upgrade().and_then(|x| x.borrow().clone())
                                    {
                                        rf();
                                    }
                                }
                            });
                            conf.present();
                        });
                    }
                    fila.append(&btn_aplicar);
                    fila.append(&btn_edit);
                    fila.append(&btn_dup);
                    fila.append(&btn_del);
                    c.append(&fila);
                    g.insert(&c, -1);
                }
            }

            if modo != 1 {
                for e in l.entradas.into_iter().filter(|e| {
                    let disp = galeria::descargado(e);
                    let pasa_modo = match modo {
                        2 => disp,
                        3 => e.favorito,
                        _ => true,
                    };
                    pasa_modo
                        && format!("{} {}", e.nombre, e.url)
                            .to_lowercase()
                            .contains(&filtro)
                }) {
                    mostrados += 1;
                    let c = caja_tarjeta();
                    let disponible = galeria::descargado(&e);
                    if disponible {
                        let img = galeria::repo(&e)
                            .ok()
                            .and_then(|ruta| galeria::captura(&ruta));
                        c.append(&miniatura_local(img, 130));
                    } else {
                        c.append(&miniatura_16_9(
                            gea::previews::clave_preview(&e.url),
                            e.url.clone(),
                            None,
                            130,
                        ));
                    }
                    let commits_nuevos = pendientes_upd.borrow().get(&e.id).copied().unwrap_or(0);
                    let sub_txt = if commits_nuevos > 0 {
                        format!("Actualización disponible (+{commits_nuevos})")
                    } else if disponible {
                        "Descargado · listo para revisar".into()
                    } else if gea::origen::repositorio(&e.url).is_ok() {
                        "Guardado · disponible para descargar".into()
                    } else {
                        "Guardado · instalación externa".into()
                    };
                    cabecera(
                        &c,
                        if disponible {
                            "folder-symbolic"
                        } else {
                            "folder-download-symbolic"
                        },
                        &e.nombre,
                        &sub_txt,
                    );
                    if commits_nuevos > 0 {
                        let badge = secundario(&format!(
                            "★ Actualización disponible ({commits_nuevos} commits nuevos)"
                        ));
                        c.append(&badge);
                    }
                    let fila = GBox::new(Orientation::Horizontal, 6);
                    let fav = boton(if e.favorito { "★" } else { "☆" });
                    fav.set_tooltip_text(Some("Favorito"));
                    let id = e.id.clone();
                    let debil2 = debil.clone();
                    let estado2 = estado.clone();
                    fav.connect_clicked(move |_| {
                        if let Err(x) = galeria::marcar_favorito(&id, !e.favorito) {
                            estado2.set_label(&x);
                        }
                        if let Some(r) = debil2.upgrade().and_then(|r| r.borrow().clone()) {
                            r();
                        }
                    });
                    fila.append(&fav);
                    let prev_btn = boton(gea::idioma::tr("cat.vista_previa"));
                    {
                        let e_prev = e.clone();
                        let est_prev = estado.clone();
                        prev_btn.connect_clicked(move |b| {
                            let e_demo = e_prev.clone();
                            let est_demo = est_prev.clone();
                            let accion_demo: Option<(&str, AccionVistaPrevia)> = if disponible {
                                Some((
                                    gea::idioma::dos("Ver cómo queda", "See it live"),
                                    Box::new(move |btn| {
                                        lanzar_vista_previa(btn, &e_demo, est_demo.clone());
                                    }),
                                ))
                            } else {
                                None
                            };
                            vista_previa_dialog(
                                b,
                                InfoVistaPrevia {
                                    titulo: &e_prev.nombre,
                                    subtitulo: &e_prev.url,
                                    descripcion: if disponible {
                                        "Repositorio descargado en tu equipo. Puedes verlo funcionando en una ventana aparte, sin cambiar tu escritorio, o pulsar «Revisar y aplicar» para elegir archivos."
                                    } else {
                                        "Entrada guardada en tu biblioteca."
                                    },
                                    url: &e_prev.url,
                                    clave_preview: gea::previews::clave_preview(&e_prev.url),
                                    preview_url: None,
                                    accion_texto: accion_demo.as_ref().map(|(t, _)| *t),
                                    accion: accion_demo.map(|(_, cb)| cb),
                                },
                            );
                        });
                    }
                    fila.append(&prev_btn);
                    if disponible {
                        let diagnostico = boton(gea::idioma::tr("sys.componentes"));
                        let entrada = e.clone();
                        diagnostico.connect_clicked(move |b| {
                            let b = b.clone();
                            let entrada = entrada.clone();
                            fondo(
                                move || {
                                    galeria::repo(&entrada)
                                        .and_then(|p| gea::componentes::analizar(&p))
                                },
                                move |r| {
                                    let l = gea::idioma::Idioma::desde(
                                        &gea::idioma::cargar_ajustes().idioma,
                                    )
                                    .unwrap_or_default();
                                    match r {
                                        Ok(i) => mensaje(&b, "Componentes del tema", &i.texto(l)),
                                        Err(e) => mensaje(&b, "No se pudo analizar", &e),
                                    }
                                },
                            );
                        });
                        fila.append(&diagnostico);
                        let btn_trad = boton(gea::idioma::tr("lib.traducir"));
                        let entrada_trad = e.clone();
                        btn_trad.connect_clicked(move |b| {
                            let b = b.clone();
                            let entrada = entrada_trad.clone();
                            let dest = if gea::idioma::es_espanol() {
                                gea::traductor::IdiomaDestino::Es
                            } else {
                                gea::traductor::IdiomaDestino::En
                            };
                            b.set_sensitive(false);
                            fondo(
                                move || {
                                    let p = galeria::repo(&entrada)?;
                                    let inf = gea::traductor::escanear_directorio(&p, dest);
                                    Ok::<_, String>((p, inf))
                                },
                                move |res| {
                                    b.set_sensitive(true);
                                    let (repo_dir, inf) = match res {
                                        Ok(x) => x,
                                        Err(e) => {
                                            mensaje(&b, gea::idioma::tr("trad.titulo"), &e);
                                            return;
                                        }
                                    };
                                    let dlg = gtk4::Window::builder()
                                        .title(gea::idioma::tr("trad.titulo"))
                                        .default_width(540)
                                        .default_height(380)
                                        .modal(true)
                                        .build();
                                    if let Some(w) = b
                                        .root()
                                        .and_then(|r| r.downcast::<gtk4::Window>().ok())
                                    {
                                        dlg.set_transient_for(Some(&w));
                                    }
                                    let box_v = GBox::new(Orientation::Vertical, 10);
                                    box_v.set_margin_top(16);
                                    box_v.set_margin_bottom(16);
                                    box_v.set_margin_start(18);
                                    box_v.set_margin_end(18);

                                    let resumen = Label::builder()
                                        .label(format!(
                                            "Archivos: {} · Textos detectados: {} · Glosario offline: {} · Pendientes de IA local: {}",
                                            inf.archivos_escaneados,
                                            inf.hallazgos.len(),
                                            inf.traducibles,
                                            inf.pendientes_ia
                                        ))
                                        .xalign(0.0)
                                        .wrap(true)
                                        .build();
                                    box_v.append(&resumen);

                                    let est = Label::builder().label("").xalign(0.0).wrap(true).build();
                                    est.add_css_class("dim-label");

                                    let mut vista = String::new();
                                    if inf.hallazgos.is_empty() {
                                        vista.push_str(gea::idioma::tr("trad.sin_textos"));
                                    } else {
                                        for h in inf.hallazgos.iter().take(12) {
                                            if let Some(s) = &h.sugerencia {
                                                vista.push_str(&format!(
                                                    "• \"{}\" → \"{}\"\n",
                                                    h.original, s
                                                ));
                                            } else {
                                                vista.push_str(&format!(
                                                    "• \"{}\" (IA local)\n",
                                                    h.original
                                                ));
                                            }
                                        }
                                    }
                                    let tv = gtk4::TextView::builder()
                                        .editable(false)
                                        .wrap_mode(gtk4::WrapMode::WordChar)
                                        .build();
                                    tv.buffer().set_text(&vista);
                                    let sw = gtk4::ScrolledWindow::builder()
                                        .child(&tv)
                                        .vexpand(true)
                                        .build();
                                    box_v.append(&sw);
                                    box_v.append(&est);

                                    let fila_b = GBox::new(Orientation::Horizontal, 8);
                                    let b_glo =
                                        Button::with_label(gea::idioma::tr("trad.aplicar_glosario"));
                                    b_glo.add_css_class("suggested-action");
                                    b_glo.set_sensitive(inf.traducibles > 0);
                                    {
                                        let dir_c = repo_dir.clone();
                                        let est_c = est.clone();
                                        b_glo.connect_clicked(move |btn| {
                                            btn.set_sensitive(false);
                                            let dir_bg = dir_c.clone();
                                            let btn2 = btn.clone();
                                            let est2 = est_c.clone();
                                            fondo(
                                                move || {
                                                    gea::traductor::aplicar_glosario_en_dir(
                                                        &dir_bg, dest,
                                                    )
                                                },
                                                move |r| {
                                                    btn2.set_sensitive(true);
                                                    match r {
                                                        Ok(n) => est2.set_label(&format!(
                                                            "Aplicados {n} reemplazos del glosario (respaldo .bak-trad)."
                                                        )),
                                                        Err(e) => est2.set_label(&e),
                                                    }
                                                },
                                            );
                                        });
                                    }
                                    let b_ia = Button::with_label(gea::idioma::tr("trad.usar_ia"));
                                    b_ia.set_sensitive(inf.pendientes_ia > 0);
                                    {
                                        let dir_c = repo_dir.clone();
                                        let est_c = est.clone();
                                        b_ia.connect_clicked(move |btn| {
                                            btn.set_sensitive(false);
                                            est_c.set_label(gea::idioma::tr("ia.consultando"));
                                            let dir_bg = dir_c.clone();
                                            let btn2 = btn.clone();
                                            let est2 = est_c.clone();
                                            fondo(
                                                move || {
                                                    gea::traductor::traducir_pendientes_con_ia(
                                                        &dir_bg, dest, None,
                                                    )
                                                },
                                                move |r| {
                                                    btn2.set_sensitive(true);
                                                    match r {
                                                        Ok(n) => est2.set_label(&format!(
                                                            "Aplicados {n} reemplazos con IA local (respaldo .bak-trad)."
                                                        )),
                                                        Err(e) => est2.set_label(&e),
                                                    }
                                                },
                                            );
                                        });
                                    }
                                    let b_cerrar = Button::with_label(gea::idioma::tr("comun.cerrar"));
                                    let dlg_c = dlg.clone();
                                    b_cerrar.connect_clicked(move |_| dlg_c.close());
                                    fila_b.append(&b_glo);
                                    fila_b.append(&b_ia);
                                    fila_b.append(&b_cerrar);
                                    box_v.append(&fila_b);

                                    dlg.set_child(Some(&box_v));
                                    dlg.present();
                                },
                            );
                        });
                        fila.append(&btn_trad);
                        if commits_nuevos > 0 {
                            let btn_upd = boton(gea::idioma::tr("lib.actualizar"));
                            let entrada_upd = e.clone();
                            let estado_upd = estado.clone();
                            let debil_upd = debil.clone();
                            let mapa_upd = pendientes_upd.clone();
                            btn_upd.connect_clicked(move |b| {
                                b.set_sensitive(false);
                                estado_upd.set_label(&format!(
                                    "Actualizando «{}»…",
                                    entrada_upd.nombre
                                ));
                                let b2 = b.clone();
                                let e_job = entrada_upd.clone();
                                let e_ui = entrada_upd.clone();
                                let est = estado_upd.clone();
                                let debil2 = debil_upd.clone();
                                let mapa2 = mapa_upd.clone();
                                fondo(
                                    move || galeria::actualizar_repo(&e_job),
                                    move |res| {
                                        b2.set_sensitive(true);
                                        match res {
                                            Ok(_) => {
                                                mapa2.borrow_mut().remove(&e_ui.id);
                                                est.set_label(&format!(
                                                    "«{}» actualizado correctamente.",
                                                    e_ui.nombre
                                                ));
                                                if let Some(rf) =
                                                    debil2.upgrade().and_then(|x| x.borrow().clone())
                                                {
                                                    rf();
                                                }
                                                let q = gtk4::MessageDialog::builder()
                                                    .modal(true)
                                                    .message_type(gtk4::MessageType::Question)
                                                    .text(format!(
                                                        "«{}» actualizado",
                                                        e_ui.nombre
                                                    ))
                                                    .secondary_text("¿Quieres revisar y reaplicar esta versión ahora con copia de seguridad y auto-rollback?")
                                                    .buttons(gtk4::ButtonsType::YesNo)
                                                    .build();
                                                if let Some(w) = b2
                                                    .root()
                                                    .and_then(|r| r.downcast::<gtk4::Window>().ok())
                                                {
                                                    q.set_transient_for(Some(&w));
                                                }
                                                let e_ap = e_ui.clone();
                                                let b_ap = b2.clone();
                                                q.connect_response(move |d, resp| {
                                                    d.close();
                                                    if resp == gtk4::ResponseType::Yes {
                                                        plan_dialog(&b_ap, &e_ap);
                                                    }
                                                });
                                                q.present();
                                            }
                                            Err(err) => {
                                                est.set_label(&format!(
                                                    "No se pudo actualizar «{}»: {err}",
                                                    e_ui.nombre
                                                ));
                                            }
                                        }
                                    },
                                );
                            });
                            fila.append(&btn_upd);
                        }
                        let aplicar = boton(gea::idioma::tr("cat.aplicar"));
                        aplicar.add_css_class("suggested-action");
                        let entrada = e.clone();
                        aplicar.connect_clicked(move |b| plan_dialog(b, &entrada));
                        fila.append(&aplicar);
                    } else if gea::origen::repositorio(&e.url).is_ok() {
                        let descargar = boton(gea::idioma::tr("cat.descargar"));
                        descargar.add_css_class("suggested-action");
                        let url = e.url.clone();
                        let estado = estado.clone();
                        let debil = debil.clone();
                        descargar.connect_clicked(move |b| {
                            let f = debil
                                .upgrade()
                                .and_then(|r| r.borrow().clone())
                                .unwrap_or_else(|| Rc::new(|| {}));
                            descargar_en(b, url.clone(), estado.clone(), f);
                        });
                        fila.append(&descargar);
                    } else if gea::paquetes::id_flathub(&e.url).is_some() {
                        let b = boton(gea::idioma::tr("lib.revisar"));
                        let u = e.url.clone();
                        let estado2 = estado.clone();
                        b.connect_clicked(move |b| flatpak_dialog(b, u.clone(), estado2.clone()));
                        fila.append(&b);
                    }
                    c.append(&fila);
                    g.insert(&c, -1);
                }
            }

            if mostrados == 0 {
                let c = caja_tarjeta();
                cabecera(
                    &c,
                    "folder-download-symbolic",
                    "Sin elementos en este filtro",
                    "Prueba otro filtro, guarda tu escritorio actual o explora Catálogo.",
                );
                g.insert(&c, -1);
            }
        }
    });
    *refrescar.borrow_mut() = Some(r.clone());
    let rr = r.clone();
    buscar.connect_changed(move |_| rr());
    let rr = r.clone();
    filtros.connect_selected_notify(move |_| rr());
    let rr = r.clone();
    actualizar.connect_clicked(move |_| rr());
    {
        let est = estado.clone();
        let mapa = pendientes_upd.clone();
        let rr = r.clone();
        buscar_upd.connect_clicked(move |b| {
            let entradas = match biblioteca::cargar(&biblioteca::ruta_datos()) {
                Ok(l) => l.entradas,
                Err(e) => {
                    est.set_label(&e);
                    return;
                }
            };
            b.set_sensitive(false);
            est.set_label("Comprobando actualizaciones en los repositorios descargados…");
            let b2 = b.clone();
            let est2 = est.clone();
            let mapa2 = mapa.clone();
            let rr2 = rr.clone();
            fondo(
                move || galeria::buscar_actualizaciones(&entradas),
                move |lista| {
                    b2.set_sensitive(true);
                    let n = lista.len();
                    let mut m = mapa2.borrow_mut();
                    m.clear();
                    for (id, commits) in lista {
                        m.insert(id, commits);
                    }
                    drop(m);
                    rr2();
                    if n == 0 {
                        est2.set_label("Todos los repositorios descargados están al día.");
                    } else {
                        est2.set_label(&format!(
                            "{n} repositorio(s) con actualizaciones disponibles."
                        ));
                    }
                },
            );
        });
    }
    let rr = r.clone();
    let est = estado.clone();
    guardar_actual.connect_clicked(move |b| guardar_actual_dialog(b, rr.clone(), est.clone()));
    let rr = r.clone();
    let est = estado.clone();
    crear_perfil.connect_clicked(move |b| crear_perfil_dialog(b, rr.clone(), est.clone()));
    let rr = r.clone();
    let mantener = refrescar.clone();
    p.connect_map(move |_| {
        let _ = &mantener;
        rr();
    });
    restaurar.connect_clicked(copias_dialog);
    r();
    p
}
fn copias_dialog(b: &Button) {
    let base = biblioteca::ruta_datos().with_file_name("copias");
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("lib.copias_titulo"))
        .modal(true)
        .default_width(570)
        .default_height(430)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    d.connect_response(|d, _| d.close());
    let c = GBox::new(Orientation::Vertical, 10);
    c.set_margin_top(16);
    c.set_margin_bottom(16);
    c.set_margin_start(16);
    c.set_margin_end(16);
    let estado = secundario("Escoge una copia completa. Los archivos retirados se conservarán.");
    c.append(&estado);
    if let Ok(rd) = std::fs::read_dir(base) {
        for e in rd.filter_map(Result::ok) {
            let copia = e.path();
            if !instalar::es_copia_valida(&copia) {
                continue;
            }
            let b = boton(&format!("Restaurar {}", e.file_name().to_string_lossy()));
            let estado = estado.clone();
            b.connect_clicked(move |b| {
                let confirm = gtk4::MessageDialog::builder()
                    .modal(true)
                    .message_type(gtk4::MessageType::Question)
                    .text("¿Restaurar esta copia?")
                    .secondary_text(
                        "Se retirarán las carpetas del perfil y se recuperará la configuración anterior.",
                    )
                    .buttons(gtk4::ButtonsType::YesNo)
                    .build();
                if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
                    confirm.set_transient_for(Some(&w));
                }
                let copia = copia.clone();
                let estado = estado.clone();
                confirm.connect_response(move |q, r| {
                    q.close();
                    if r == gtk4::ResponseType::Yes {
                        let c = copia.clone();
                        let estado = estado.clone();
                        fondo(
                            move || {
                                if gea::juego::hay_juego() {
                                    return Err("No se restaurará durante un juego".into());
                                }
                                let cfg = config()?;
                                let datos = gea::complementos::datos_usuario()?;
                                let permitidos = [
                                    cfg.clone(),
                                    datos.join("themes"),
                                    datos.join("icons"),
                                    datos.join("fonts"),
                                    datos.join("gnome-shell/extensions"),
                                    datos.join("plasma/plasmoids"),
                                ];
                                let destino = instalar::destino_copia(&c).unwrap_or(cfg);
                                if !permitidos.contains(&destino) {
                                    return Err("Destino de copia no permitido".into());
                                }
                                instalar::deshacer(&c, &destino)
                            },
                            move |res| {
                                estado.set_label(&match res {
                                    Ok(()) => "Copia restaurada. Cierra sesión si es necesario.".into(),
                                    Err(e) => e,
                                });
                            },
                        );
                    }
                });
                confirm.present();
            });
            c.append(&b);
        }
    }
    d.content_area().append(&desplazar(&c));
    d.present();
}

fn flatpak_dialog(b: &Button, url: String, estado: Label) {
    b.set_sensitive(false);
    estado.set_label("Consultando referencia y permisos de Flathub…");
    let b = b.clone();
    fondo(
        move || gea::paquetes::revisar(&url),
        move |r| {
            b.set_sensitive(true);
            let plan = match r {
                Ok(p) => p,
                Err(e) => {
                    estado.set_label(&e);
                    return;
                }
            };
            let d = gtk4::Dialog::builder()
                .title(gea::idioma::tr("cat.flatpak_titulo"))
                .modal(true)
                .default_width(670)
                .default_height(530)
                .build();
            if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
                d.set_transient_for(Some(&w));
            }
            d.add_button("Cancelar", gtk4::ResponseType::Cancel);
            let aplicar = d.add_button("Instalar para mi usuario", gtk4::ResponseType::Apply);
            aplicar.add_css_class("suggested-action");
            aplicar.set_sensitive(false);
            let c = GBox::new(Orientation::Vertical, 12);
            c.set_margin_top(18);
            c.set_margin_bottom(18);
            c.set_margin_start(20);
            c.set_margin_end(20);
            c.append(&texto(&format!(
                "{} · Flathub oficial
{}
Se descargarán la aplicación y sus dependencias. Sin sudo, sin iniciar la aplicación.",
                plan.id, plan.referencia
            )));
            let v = gtk4::TextView::builder()
                .editable(false)
                .monospace(true)
                .wrap_mode(gtk4::WrapMode::WordChar)
                .build();
            v.buffer().set_text(&plan.metadatos);
            c.append(&desplazar(&v));
            let acepta = CheckButton::with_label(
                "He revisado los permisos de la aplicación y autorizo su instalación.",
            );
            c.append(&acepta);
            let a = aplicar.clone();
            acepta.connect_toggled(move |c| a.set_sensitive(c.is_active()));
            d.content_area().append(&c);
            let estado = estado.clone();
            let en_curso = Cell::new(false);
            d.connect_response(move |d, r| {
                if en_curso.get() {
                    return;
                }
                if r != gtk4::ResponseType::Apply {
                    d.close();
                    return;
                }
                if !acepta.is_active() {
                    return;
                }
                en_curso.set(true);
                d.close();
                estado.set_label("Instalando mediante Flatpak…");
                let plan = plan.clone();
                let estado = estado.clone();
                let boton = b.clone();
                boton.set_sensitive(false);
                fondo(
                    move || gea::paquetes::instalar(&plan),
                    move |res| {
                        boton.set_sensitive(true);
                        estado.set_label(&res.unwrap_or_else(|e| e));
                    },
                );
            });
            d.present();
        },
    );
}

fn fuentes_dialog(b: &Button, actualizar: Rc<dyn Fn()>) {
    let d = gtk4::Dialog::builder()
        .title(gea::idioma::tr("cat.fuentes_titulo"))
        .modal(true)
        .default_width(620)
        .default_height(530)
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cerrar", gtk4::ResponseType::Close);
    d.connect_response(|d, _| d.close());
    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(18);
    c.set_margin_bottom(18);
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.append(&texto("Barridas automáticas: GitHub, GitLab, Codeberg, AUR, GNOME Extensions, KDE Store, Pling, Flathub y Lemmy. Reddit queda como enlace externo. También puedes importar un catálogo JSON."));
    for (nombre, url) in [
        ("KDE Store · temas y widgets", "https://store.kde.org/"),
        (
            "GNOME Extensions · extensiones",
            "https://extensions.gnome.org/",
        ),
        ("Pling · personalización", "https://www.pling.com/"),
        (
            "Flathub · aplicaciones y complementos",
            "https://flathub.org/",
        ),
        ("Reddit · unixporn", "https://www.reddit.com/r/unixporn/"),
        (
            "Lemmy · unixporn",
            "https://lemmy.world/c/unixporn@lemmy.ml",
        ),
    ] {
        c.append(&gtk4::LinkButton::with_label(url, nombre));
    }
    let ruta = Entry::builder()
        .placeholder_text("/ruta/a/catalogo.json")
        .hexpand(true)
        .build();
    c.append(&texto("Importar catálogo comunitario (formato Gea v1)"));
    let fila = GBox::new(Orientation::Horizontal, 8);
    fila.append(&ruta);
    let importar = boton("Importar");
    fila.append(&importar);
    c.append(&fila);
    let estado = secundario("Solo se incorporan metadatos; no se descarga ni ejecuta contenido.");
    c.append(&estado);
    importar.connect_clicked(move |b| {
        let ruta = PathBuf::from(ruta.text().as_str());
        let b = b.clone();
        let estado = estado.clone();
        let actualizar = actualizar.clone();
        b.set_sensitive(false);
        fondo(
            move || explorador::importar_archivo(&ruta),
            move |r| {
                b.set_sensitive(true);
                estado.set_label(&match r {
                    Ok(n) => {
                        actualizar();
                        format!("{n} publicaciones incorporadas")
                    }
                    Err(e) => e,
                });
            },
        );
    });
    d.content_area().append(&desplazar(&c));
    d.present();
}

pub fn explorar_ui_con_paleta(on_extraer_paleta: Rc<dyn Fn(PathBuf)>) -> GBox {
    let p = pagina(
        gea::idioma::tr("cat.titulo"),
        gea::idioma::tr("cat.subtitulo_explorar"),
    );
    let fila = GBox::new(Orientation::Horizontal, 8);
    let mut etiquetas = vec![gea::idioma::tr("cat.todas_categorias")];
    etiquetas.extend(explorador::CATEGORIAS.iter().map(|(_, n, _)| *n));
    let categoria = DropDown::from_strings(&etiquetas);
    let filtro = Entry::builder()
        .placeholder_text(gea::idioma::tr("cat.filtro_hint"))
        .hexpand(true)
        .build();
    if std::env::args().any(|a| a == "--dolphin") {
        if let Some(i) = explorador::CATEGORIAS
            .iter()
            .position(|(id, _, _)| *id == "dolphin")
        {
            categoria.set_selected(i as u32 + 1);
        }
    }
    let barrer = boton(gea::idioma::tr("cat.buscar"));
    barrer.add_css_class("suggested-action");
    fila.append(&categoria);
    fila.append(&filtro);
    fila.append(&barrer);
    p.append(&fila);
    let f2 = GBox::new(Orientation::Horizontal, 8);
    let licencia = CheckButton::with_label(gea::idioma::tr("cat.solo_licencia"));
    licencia.set_active(false);
    f2.append(&licencia);
    let mut fuentes = vec![gea::idioma::tr("cat.todas_fuentes")];
    fuentes.extend(gea::proveedores::FUENTES.iter().map(|f| f.nombre()));
    fuentes.push(gea::idioma::tr("cat.otras_fuentes"));
    let fuente = DropDown::from_strings(&fuentes);
    f2.append(&fuente);
    let boton_fuentes = boton(gea::idioma::tr("cat.fuentes_btn"));
    f2.append(&boton_fuentes);
    let proponer = boton(gea::idioma::dos("Proponer un tema", "Suggest a theme"));
    proponer.connect_clicked(|_| {
        let _ = gtk4::gio::AppInfo::launch_default_for_uri(
            "https://github.com/pilahito/gea/issues/new?template=proponer-proyecto.yml",
            None::<&gtk4::gio::AppLaunchContext>,
        );
    });
    f2.append(&proponer);
    p.append(&f2);

    let fila_rapida = GBox::new(Orientation::Horizontal, 6);
    for (etiq, id_cat) in [
        (gea::idioma::tr("cat.todos"), ""),
        (gea::idioma::tr("cat.escritorios"), "shells"),
        (gea::idioma::tr("cat.widgets"), "widgets"),
        (gea::idioma::tr("cat.docks"), "docks"),
        (gea::idioma::tr("cat.fondos"), "fondos"),
        (gea::idioma::tr("cat.temas"), "temas"),
        (gea::idioma::tr("cat.iconos"), "iconos"),
        (gea::idioma::tr("cat.cursores"), "cursores"),
        (gea::idioma::tr("cat.fuentes"), "fuentes"),
    ] {
        let b = boton(etiq);
        b.add_css_class("gea-pill");
        let cat_dd = categoria.clone();
        let target_idx = if id_cat.is_empty() {
            0
        } else {
            explorador::CATEGORIAS
                .iter()
                .position(|(k, _, _)| *k == id_cat)
                .map(|i| i as u32 + 1)
                .unwrap_or(0)
        };
        b.connect_clicked(move |_| cat_dd.set_selected(target_idx));
        fila_rapida.append(&b);
    }
    let pill_unixporn = boton("r/unixporn");
    pill_unixporn.add_css_class("gea-pill");
    let actualizar_badge_up: Rc<dyn Fn(usize)> = Rc::new({
        let b = pill_unixporn.clone();
        move |nuevos: usize| {
            if nuevos > 0 {
                b.set_label(&format!("r/unixporn ({nuevos})"));
            } else {
                b.set_label("r/unixporn");
            }
        }
    });
    {
        let on_pal = on_extraer_paleta.clone();
        let on_cnt = actualizar_badge_up.clone();
        pill_unixporn.connect_clicked(move |b| {
            crate::ui_unixporn::abrir_dialogo_unixporn(b, on_pal.clone(), on_cnt.clone());
        });
    }
    fila_rapida.append(&pill_unixporn);
    let pill_ia = boton(gea::idioma::tr("cat.ia_local"));
    pill_ia.add_css_class("gea-pill");
    pill_ia.connect_clicked(crate::ui_ia::abrir_dialogo_ia_local);
    fila_rapida.append(&pill_ia);
    let scroll_rapida = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .hexpand(true)
        .child(&fila_rapida)
        .build();
    p.append(&scroll_rapida);
    crate::ui_unixporn::iniciar_auto_escaneo_fondo(
        p.upcast_ref::<gtk4::Widget>(),
        actualizar_badge_up,
    );
    let estado = secundario("");
    p.append(&estado);
    let g = grilla();
    p.append(&desplazar(&g));
    let pagina = Rc::new(Cell::new(0usize));
    let navegacion = GBox::new(Orientation::Horizontal, 8);
    let anterior = boton(gea::idioma::tr("cat.anterior"));
    let siguiente = boton(gea::idioma::tr("cat.siguiente"));
    let contador = secundario("");
    contador.set_hexpand(true);
    navegacion.append(&anterior);
    navegacion.append(&contador);
    navegacion.append(&siguiente);
    p.append(&navegacion);
    let mezclar_curadas = |e: &mut explorador::Explorador| {
        for s in gea::catalogo::cargar() {
            let cand = gea::catalogo::a_candidato(&s);
            let clave = gea::origen::identidad_enlace(&cand.url).unwrap_or_else(|| cand.id.clone());
            e.fichas.entry(clave).or_insert(explorador::Ficha {
                candidato: cand,
                categorias: vec!["shells".into()],
                ultima_vez: u64::MAX,
            });
        }
        for ficha in explorador::fichas_curadas_todas() {
            let clave = gea::origen::identidad_enlace(&ficha.candidato.url)
                .unwrap_or_else(|| ficha.candidato.id.clone());
            let entry = e.fichas.entry(clave).or_insert_with(|| ficha.clone());
            for cat in ficha.categorias {
                if !entry.categorias.iter().any(|c| c == &cat) {
                    entry.categorias.push(cat);
                }
            }
            if entry.candidato.licencia.is_none() {
                entry.candidato.licencia = ficha.candidato.licencia.clone();
            }
        }
    };
    let mut inicial = explorador::cargar(&explorador::ruta()).unwrap_or_default();
    mezclar_curadas(&mut inicial);
    let cache = Rc::new(RefCell::new(inicial));
    let pintar: Rc<dyn Fn()> = Rc::new({
        let g = g.clone();
        let categoria = categoria.clone();
        let filtro = filtro.clone();
        let licencia = licencia.clone();
        let fuente = fuente.clone();
        let cache = cache.clone();
        let contador = contador.clone();
        let anterior = anterior.clone();
        let siguiente = siguiente.clone();
        let pagina = pagina.clone();
        let estado = estado.clone();
        move || {
            limpiar(&g);
            let e = cache.borrow();
            let elegida = gea::proveedores::FUENTES.get(fuente.selected().wrapping_sub(1) as usize);
            let otras = fuente.selected() as usize == gea::proveedores::FUENTES.len() + 1;
            let k = explorador::CATEGORIAS
                .get(categoria.selected().wrapping_sub(1) as usize)
                .map(|(k, _, _)| *k);
            let texto_filtro = filtro.text().to_lowercase();
            let mut fichas = e
                .fichas
                .values()
                .filter(|f| {
                    k.is_none_or(|k| f.categorias.iter().any(|c| c == k))
                        && elegida.is_none_or(|p| {
                            gea::origen::host_https(&f.candidato.url) == Some(p.host())
                        })
                        && (!otras
                            || !gea::proveedores::FUENTES.iter().any(|p| {
                                gea::origen::host_https(&f.candidato.url) == Some(p.host())
                            }))
                        && (!licencia.is_active()
                            || f.candidato
                                .licencia
                                .as_ref()
                                .is_some_and(|l| l != "NOASSERTION" && l != "OTHER"))
                        && {
                            let texto = format!(
                                "{} {}",
                                f.candidato.nombre_completo, f.candidato.descripcion
                            )
                            .to_lowercase();
                            texto_filtro
                                .split_whitespace()
                                .all(|palabra| texto.contains(palabra))
                        }
                })
                .collect::<Vec<_>>();
            // Las descargas, votos y estrellas no son magnitudes comparables entre fuentes.
            // Ordenar por popularidad solo cuando se elige una fuente concreta; en el catálogo
            // general aparecen primero las fichas actualizadas recientemente.
            if elegida.is_some() {
                fichas.sort_by_key(|f| std::cmp::Reverse(f.candidato.estrellas));
            } else {
                fichas.sort_by_key(|f| std::cmp::Reverse(f.ultima_vez));
            }
            let total = fichas.len();
            let actual = pagina.get().min(total.saturating_sub(1) / 20);
            pagina.set(actual);
            contador.set_label(&if gea::idioma::es_espanol() {
                format!(
                    "{total} resultados · página {} de {}",
                    actual + 1,
                    total.div_ceil(20).max(1)
                )
            } else {
                format!(
                    "{total} results · page {} of {}",
                    actual + 1,
                    total.div_ceil(20).max(1)
                )
            });
            anterior.set_sensitive(actual > 0);
            siguiente.set_sensitive((actual + 1) * 20 < total);
            if total == 0 {
                let c = caja_tarjeta();
                cabecera(
                    &c,
                    "system-search-symbolic",
                    gea::idioma::tr("cat.sin_resultados"),
                    gea::idioma::tr("cat.sin_resultados_sub"),
                );
                g.insert(&c, -1);
            }
            for f in fichas.into_iter().skip(actual * 20).take(20) {
                let c = caja_tarjeta();
                let cand = &f.candidato;
                let categoria_txt = explorador::etiqueta_categoria_real(f);
                let clave_prev = gea::previews::clave_preview(&cand.url);
                c.append(&miniatura_16_9(
                    clave_prev.clone(),
                    cand.url.clone(),
                    cand.preview_url.clone(),
                    108,
                ));
                cabecera(
                    &c,
                    "package-x-generic-symbolic",
                    &cand.nombre_completo,
                    &format!("{} · {categoria_txt}", gea::origen::etiqueta(&cand.url)),
                );
                let desc = texto(&cand.descripcion);
                desc.set_lines(2);
                desc.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                c.append(&desc);
                let es_es = gea::idioma::es_espanol();
                let ind_raw = gea::proveedores::fuente_url(&cand.url)
                    .map(|p| p.indicador())
                    .unwrap_or(if es_es { "Catálogo curado" } else { "Curated" });
                let ind = if es_es {
                    ind_raw.to_string()
                } else {
                    ind_raw
                        .replace("Estrellas", "Stars")
                        .replace("Descargas", "Downloads")
                        .replace("Votos", "Votes")
                };
                let sin_lic = if es_es {
                    "Sin licencia declarada"
                } else {
                    "No license declared"
                };
                c.append(&secundario(&format!(
                    "{ind} {}  ·  {}",
                    cand.estrellas,
                    cand.licencia.as_deref().unwrap_or(sin_lic)
                )));
                let acciones = GBox::new(Orientation::Horizontal, 6);
                let guardar = boton(gea::idioma::tr("cat.guardar"));
                let prev = boton(gea::idioma::tr("cat.vista_previa"));
                let descargable = gea::origen::repositorio(&cand.url).is_ok();
                let flatpak = gea::paquetes::id_flathub(&cand.url).is_some();
                let descargar = boton(if flatpak {
                    gea::idioma::tr("lib.revisar")
                } else if descargable {
                    gea::idioma::tr("cat.descargar")
                } else if es_es {
                    "Abrir"
                } else {
                    "Open"
                });
                descargar.add_css_class("suggested-action");
                let url = cand.url.clone();
                let estado2 = estado.clone();
                guardar.connect_clicked(move |b| match galeria::guardar_url(&url, true) {
                    Ok(_) => {
                        b.set_label(if es_es { "Guardado" } else { "Saved" });
                        b.set_sensitive(false);
                        estado2.set_label(if es_es {
                            "Añadido a Mi biblioteca"
                        } else {
                            "Added to Library"
                        });
                    }
                    Err(e) => estado2.set_label(&e),
                });
                let url = cand.url.clone();
                let estado2 = estado.clone();
                descargar.connect_clicked(move |b| {
                    if descargable {
                        descargar_en(b, url.clone(), estado2.clone(), Rc::new(|| {}));
                    } else if flatpak {
                        flatpak_dialog(b, url.clone(), estado2.clone());
                    } else {
                        let _ = gtk4::gio::AppInfo::launch_default_for_uri(
                            &url,
                            None::<&gtk4::gio::AppLaunchContext>,
                        );
                    }
                });
                {
                    let nom = cand.nombre_completo.clone();
                    let sub = format!("{} · {categoria_txt}", gea::origen::etiqueta(&cand.url));
                    let dsc = cand.descripcion.clone();
                    let u = cand.url.clone();
                    let purl = cand.preview_url.clone();
                    let kp = clave_prev;
                    let est = estado.clone();
                    prev.connect_clicked(move |b| {
                        let u_cb = u.clone();
                        let e_cb = est.clone();
                        vista_previa_dialog(
                            b,
                            InfoVistaPrevia {
                                titulo: &nom,
                                subtitulo: &sub,
                                descripcion: &dsc,
                                url: &u,
                                clave_preview: kp.clone(),
                                preview_url: purl.clone(),
                                accion_texto: Some("Guardar en biblioteca"),
                                accion: Some(Box::new(move |_| {
                                    match galeria::guardar_url(&u_cb, true) {
                                        Ok(_) => e_cb.set_label("Guardado en Biblioteca."),
                                        Err(err) => e_cb.set_label(&err),
                                    }
                                })),
                            },
                        );
                    });
                }
                acciones.append(&prev);
                acciones.append(&guardar);
                acciones.append(&descargar);
                if explorador::es_widget_o_complemento(f) {
                    let capa_btn = boton(gea::idioma::tr("cat.mas_capa"));
                    capa_btn
                        .set_tooltip_text(Some("Añadir a mi escritorio como capa independiente"));
                    let tipo_capa = tipo_capa_de_ficha(f);
                    let capa = gea::capas::Capa {
                        id: gea::previews::clave_preview(&cand.url),
                        nombre: cand.nombre_completo.clone(),
                        tipo: tipo_capa,
                        url: cand.url.clone(),
                        activa: true,
                    };
                    let est = estado.clone();
                    capa_btn.connect_clicked(move |_| {
                        match gea::capas::agregar_en(&gea::capas::ruta_capas(), capa.clone()) {
                            Ok(()) => est.set_label(&format!("Añadido como capa: {}", capa.nombre)),
                            Err(e) => est.set_label(&e),
                        }
                    });
                    acciones.append(&capa_btn);

                    let perf_btn = boton(gea::idioma::tr("cat.mas_perfil"));
                    perf_btn.set_tooltip_text(Some(
                        "Asociar este elemento a un perfil propio en Biblioteca",
                    ));
                    let nom_elem = cand.nombre_completo.clone();
                    let es_widget = matches!(
                        tipo_capa,
                        gea::capas::TipoCapa::Widget | gea::capas::TipoCapa::Dock
                    );
                    let est_p = estado.clone();
                    perf_btn.connect_clicked(move |b| {
                        let perfiles =
                            gea::perfiles::listar_perfiles_en(&gea::perfiles::dir_perfiles());
                        if perfiles.is_empty() {
                            est_p.set_label(
                                "Primero crea un perfil propio en la pestaña Biblioteca.",
                            );
                            return;
                        }
                        let d = gtk4::Dialog::builder()
                            .title(gea::idioma::tr("lib.anadir_perfil"))
                            .modal(true)
                            .default_width(380)
                            .build();
                        if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
                            d.set_transient_for(Some(&w));
                        }
                        d.add_button("Cancelar", gtk4::ResponseType::Cancel);
                        let ok = d.add_button("Añadir", gtk4::ResponseType::Accept);
                        ok.add_css_class("suggested-action");
                        let box_d = GBox::new(Orientation::Vertical, 10);
                        box_d.set_margin_top(16);
                        box_d.set_margin_bottom(16);
                        box_d.set_margin_start(18);
                        box_d.set_margin_end(18);
                        box_d.append(&texto(&format!(
                            "Asociar «{nom_elem}» como {} a:",
                            if es_widget { "widget" } else { "complemento" }
                        )));
                        let nombres: Vec<String> =
                            perfiles.iter().map(|p| p.nombre.clone()).collect();
                        let refs: Vec<&str> = nombres.iter().map(String::as_str).collect();
                        let dd = DropDown::from_strings(&refs);
                        box_d.append(&dd);
                        d.content_area().append(&box_d);
                        let est_ok = est_p.clone();
                        let elem_ok = nom_elem.clone();
                        d.connect_response(move |d, r| {
                            let idx = dd.selected() as usize;
                            d.close();
                            if r != gtk4::ResponseType::Accept {
                                return;
                            }
                            if let Some(pf) = perfiles.get(idx) {
                                match gea::perfiles::agregar_complemento_en(
                                    &gea::perfiles::dir_perfiles(),
                                    &pf.id,
                                    &elem_ok,
                                    es_widget,
                                ) {
                                    Ok(upd) => est_ok.set_label(&format!(
                                        "«{elem_ok}» añadido al perfil «{}».",
                                        upd.nombre
                                    )),
                                    Err(e) => est_ok.set_label(&e),
                                }
                            }
                        });
                        d.present();
                    });
                    acciones.append(&perf_btn);
                }
                c.append(&acciones);
                g.insert(&c, -1);
            }
        }
    });
    let recargar: Rc<dyn Fn()> = Rc::new({
        let cache = cache.clone();
        let pintar = pintar.clone();
        let estado = estado.clone();
        move || match explorador::cargar(&explorador::ruta()) {
            Ok(mut e) => {
                mezclar_curadas(&mut e);
                *cache.borrow_mut() = e;
                pintar();
            }
            Err(e) => estado.set_label(&e),
        }
    });
    let r = recargar.clone();
    boton_fuentes.connect_clicked(move |b| fuentes_dialog(b, r.clone()));
    for campo in [&categoria, &fuente] {
        let p = pintar.clone();
        let n = pagina.clone();
        campo.connect_selected_notify(move |_| {
            n.set(0);
            p();
        });
    }
    let r = pintar.clone();
    let n = pagina.clone();
    filtro.connect_changed(move |_| {
        n.set(0);
        r();
    });
    let r = pintar.clone();
    let n = pagina.clone();
    licencia.connect_toggled(move |_| {
        n.set(0);
        r();
    });
    let r = pintar.clone();
    let n = pagina.clone();
    anterior.connect_clicked(move |_| {
        n.set(n.get().saturating_sub(1));
        r();
    });
    let r = pintar.clone();
    let n = pagina.clone();
    siguiente.connect_clicked(move |_| {
        n.set(n.get() + 1);
        r();
    });
    let escanear: Rc<dyn Fn()> = Rc::new({
        let b = barrer.clone();
        let filtro = filtro.clone();
        let estado = estado.clone();
        let categoria = categoria.clone();
        let fuente = fuente.clone();
        let p = recargar.clone();
        move || {
            if !b.is_sensitive() {
                return;
            }
            if fuente.selected() as usize == gea::proveedores::FUENTES.len() + 1 {
                estado.set_label(
                    "Importa un catálogo comunitario o abre una de las fuentes externas.",
                );
                return;
            }
            let origen = gea::proveedores::FUENTES
                .get(fuente.selected().wrapping_sub(1) as usize)
                .copied();
            b.set_sensitive(false);
            estado.set_label(gea::idioma::tr("cat.buscando"));
            let id = explorador::CATEGORIAS
                .get(categoria.selected().wrapping_sub(1) as usize)
                .map(|(k, _, _)| k.to_string());
            let b = b.clone();
            let estado = estado.clone();
            let p = p.clone();
            let consulta = filtro.text().trim().to_owned();
            fondo(
                move || {
                    if consulta.is_empty() {
                        explorador::actualizar(id.as_deref(), origen)
                    } else {
                        explorador::buscar_texto(&consulta, id.as_deref(), origen)
                    }
                },
                move |r| {
                    b.set_sensitive(true);
                    match r {
                        Ok(res) => {
                            estado.set_label(&format!(
                                "{} proyectos nuevos · {} búsquedas{}",
                                res.nuevos,
                                res.consultadas,
                                if res.aviso.is_some() {
                                    " · avisos disponibles en tooltip"
                                } else {
                                    ""
                                }
                            ));
                            estado.set_tooltip_text(res.aviso.as_deref());
                        }
                        Err(e) => {
                            estado.set_label(
                                "Error al actualizar fuentes (pasa el ratón para ver detalle).",
                            );
                            estado.set_tooltip_text(Some(&e));
                        }
                    }
                    p();
                },
            );
        }
    });
    let scan = escanear.clone();
    barrer.connect_clicked(move |_| scan());
    let scan = escanear.clone();
    filtro.connect_activate(move |_| scan());
    let primera = Cell::new(true);
    let r = recargar.clone();
    let scan = escanear.clone();
    p.connect_map(move |_| {
        r();
        if primera.replace(false)
            && explorador::cargar(&explorador::ruta()).is_ok_and(|e| e.requiere_actualizacion())
        {
            scan();
        }
    });
    pintar();
    p
}
