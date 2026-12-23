//! Widget nativo GTK4 para la biblioteca y el catálogo, con trabajo de red fuera del hilo GTK.
use gea::{biblioteca, explorador, galeria, instalar};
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
    g.set_min_children_per_line(1);
    g.set_max_children_per_line(2);
    g.set_column_spacing(12);
    g.set_row_spacing(12);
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
    let d = gtk4::Dialog::builder()
        .title(format!("Aplicar · {}", e.nombre))
        .modal(true)
        .default_width(670)
        .default_height(610)
        .build();
    if let Some(w) = boton.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        d.set_transient_for(Some(&w));
    }
    d.add_button("Cancelar", gtk4::ResponseType::Cancel);
    let aplicar = d.add_button("Aplicar selección", gtk4::ResponseType::Apply);
    aplicar.add_css_class("suggested-action");
    aplicar.set_sensitive(false);
    let contenido = GBox::new(Orientation::Vertical, 12);
    contenido.set_margin_top(18);
    contenido.set_margin_bottom(18);
    contenido.set_margin_start(20);
    contenido.set_margin_end(20);
    contenido.append(&texto("Selecciona únicamente las carpetas que quieras activar. Las anteriores se guardarán en una copia; no se ejecutarán instaladores ni se pedirá sudo para archivos de usuario."));
    let bloqueado = !plan.sesiones_faltan.is_empty() || !plan.motores_faltan.is_empty();
    if bloqueado {
        let l = texto(&format!(
            "Dependencias no detectadas: {}. Instálalas por separado antes de aplicar.",
            plan.sesiones_faltan
                .iter()
                .chain(plan.motores_faltan.iter())
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ));
        l.add_css_class("gea-banner-warn");
        contenido.append(&l);
    }
    let mut opciones = vec![];
    for p in &plan.pasos {
        let n = p
            .destino
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let c = CheckButton::with_label(&format!(
            "{} → {} {}",
            n,
            p.destino.display(),
            if p.reemplaza {
                "(reemplaza; se guarda copia)"
            } else {
                "(nuevo)"
            }
        ));
        contenido.append(&c);
        opciones.push((n, c));
    }
    for n in &plan.dudosas {
        let c = CheckButton::with_label(&format!(
            "{n} → {} (no reconocido; {})",
            destino.join(n).display(),
            if std::fs::symlink_metadata(destino.join(n)).is_ok() {
                "reemplaza"
            } else {
                "nuevo"
            }
        ));
        contenido.append(&c);
        opciones.push((n.clone(), c));
    }
    if !plan.de_sistema.is_empty() {
        contenido.append(&secundario(&format!(
            "Fuera del plan (administrador): {}",
            plan.de_sistema.join(", ")
        )));
    }
    let acepta=CheckButton::with_label("He revisado el origen y acepto que sus ajustes podrían ejecutar comandos al iniciar sesión.");
    contenido.append(&acepta);
    let dudas = plan.dudosas.clone();
    instalar::incluir(&mut plan, &dudas, &destino);
    let estado =
        secundario("No se seguirá ningún enlace simbólico. No se reiniciará automáticamente.");
    contenido.append(&estado);
    d.content_area().append(&desplazar(&contenido));
    let opciones = Rc::new(opciones);
    let validar: Rc<dyn Fn()> = Rc::new({
        let a = aplicar.clone();
        let acepta = acepta.clone();
        let o = opciones.clone();
        move || {
            a.set_sensitive(
                !bloqueado && acepta.is_active() && o.iter().any(|(_, c)| c.is_active()),
            )
        }
    });
    for (_, c) in opciones.iter() {
        let v = validar.clone();
        c.connect_toggled(move |_| v());
    }
    let v = validar.clone();
    acepta.connect_toggled(move |_| v());
    // La cancelación no toca archivos. Recalcular y comparar el plan tras la revisión.
    let confirmado = Rc::new(Cell::new(false));
    let plan = Rc::new(RefCell::new(Some(plan)));
    let estado2 = estado.clone();
    d.connect_response(move |d,r|{
        if confirmado.get() {
            return;
        }
        if r != gtk4::ResponseType::Apply {
            d.close();
            return;
        }
        if bloqueado||!acepta.is_active(){return;}
        let elegidas:Vec<String>=opciones.iter().filter(|(_,c)|c.is_active()).map(|(n,_)|n.clone()).collect();if elegidas.is_empty(){return;}
        let Some(mut plan)=plan.borrow_mut().take()else{return};plan.pasos.retain(|p|elegidas.iter().any(|n|p.destino.file_name().is_some_and(|x|x==n.as_str())));
        let base = match biblioteca::ruta_datos().parent() {
            Some(p) => p.to_path_buf(),
            None => return,
        };
        let sello = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let copia_id = format!("perfil-{sello}");
        let copia = base.join("copias").join(&copia_id);
        let plat = plan
            .plataformas
            .first()
            .map(|p| p.nombre.to_string())
            .unwrap_or_else(|| "desconocida".into());
        let destino_cfg = config().ok();
        confirmado.set(true);
        aplicar.set_sensitive(false);
        d.set_deletable(false);
        if let Some(w) = d.widget_for_response(gtk4::ResponseType::Cancel) {
            w.set_sensitive(false);
        }
        estado2.set_label("Preparando copia, aplicando hardware y activando resguardo…");
        for (_, c) in opciones.iter() {
            c.set_sensitive(false);
        }
        acepta.set_sensitive(false);
        let d = d.clone();
        let estado = estado2.clone();
        fondo(
            move || -> Result<(PathBuf, Option<String>), String> {
                if gea::juego::hay_juego() {
                    return Err(
                        "Hay un juego abierto o no se pudo comprobar. No se cambió nada.".into(),
                    );
                }
                let dir_hw = gea::hardware::dir_hardware();
                if let Some(cfg) = &destino_cfg {
                    let _ = gea::hardware::capturar_hardware(cfg, &dir_hw, false);
                }
                let (copia_creada, _) = instalar::aplicar_con_hardware(&plan, &copia, &dir_hw)?;
                let aviso_rb = if let Some(cfg) = &destino_cfg {
                    gea::rollback::iniciar_transaccion(
                        &copia_id,
                        &plat,
                        cfg,
                        gea::rollback::SEGUNDOS_POR_DEFECTO,
                    )
                    .err()
                } else {
                    None
                };
                Ok((copia_creada, aviso_rb))
            },
            move |r| {
                d.set_deletable(true);
                if let Some(w) = d.widget_for_response(gtk4::ResponseType::Cancel) {
                    w.set_sensitive(true);
                }
                match r {
                    Ok((p, aviso_rb)) => {
                        if let Some(aviso) = aviso_rb {
                            estado.set_label(&format!(
                                "Aplicado. Copia: {}. No se pudo activar auto-rollback: {aviso}",
                                p.display()
                            ));
                            d.add_button("Cerrar", gtk4::ResponseType::Close);
                            d.connect_response(|d, r| {
                                if r == gtk4::ResponseType::Close
                                    || r == gtk4::ResponseType::Cancel
                                {
                                    d.close();
                                }
                            });
                        } else {
                            let padre = d.transient_for();
                            d.close();
                            mostrar_cuenta_atras_rollback(padre, p);
                        }
                    }
                    Err(e) => {
                        estado.set_label(&format!("No se completó: {e}"));
                        d.add_button("Cerrar", gtk4::ResponseType::Close);
                        d.connect_response(|d, r| {
                            if r == gtk4::ResponseType::Close || r == gtk4::ResponseType::Cancel {
                                d.close();
                            }
                        });
                    }
                }
            },
        );
    });
    d.present();
}

/// Diálogo modal de confirmación con cuenta atrás de 30 s tras aplicar un cambio.
/// Si expira o el usuario pulsa «Revertir ahora», restaura la copia validando su SHA-256.
fn mostrar_cuenta_atras_rollback(padre: Option<gtk4::Window>, copia: PathBuf) {
    let d = gtk4::Dialog::builder()
        .title("¿Mantener los cambios?")
        .modal(true)
        .deletable(false)
        .default_width(480)
        .build();
    if let Some(w) = padre.as_ref() {
        d.set_transient_for(Some(w));
    }
    let revertir = d.add_button("Revertir ahora", gtk4::ResponseType::Reject);
    revertir.add_css_class("destructive-action");
    let mantener = d.add_button("Mantener cambios", gtk4::ResponseType::Accept);
    mantener.add_css_class("suggested-action");

    let c = GBox::new(Orientation::Vertical, 12);
    c.set_margin_top(18);
    c.set_margin_bottom(18);
    c.set_margin_start(20);
    c.set_margin_end(20);
    let restantes = Rc::new(Cell::new(gea::rollback::SEGUNDOS_POR_DEFECTO));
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
            fondo(gea::rollback::revertir_ahora, move |res| {
                match res {
                    Ok(_) => d_done.close(),
                    Err(e) => {
                        c_done.set_label(&format!("No se pudo revertir: {e}"));
                        d_done.set_deletable(true);
                    }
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
            fondo(gea::rollback::revertir_ahora, move |res| {
                match res {
                    Ok(_) => d_done.close(),
                    Err(e) => {
                        c_done.set_label(&format!("No se pudo revertir: {e}"));
                        d_done.set_deletable(true);
                    }
                }
            });
        }
    });
    d.present();
}

fn descargar_en(b: &Button, url: String, estado: Label, fin: Rc<dyn Fn()>) {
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

pub fn biblioteca_ui() -> GBox {
    let p = pagina(
        "Mi biblioteca",
        "Guarda perfiles y complementos para tenerlos disponibles otro día.",
    );
    let controles = GBox::new(Orientation::Horizontal, 8);
    let buscar = Entry::builder()
        .placeholder_text("Buscar en mi biblioteca")
        .hexpand(true)
        .build();
    let actualizar = boton("Actualizar");
    let restaurar = boton("Copias de seguridad");
    controles.append(&buscar);
    controles.append(&actualizar);
    controles.append(&restaurar);
    p.append(&controles);
    let estado = secundario("");
    p.append(&estado);
    let g = grilla();
    p.append(&desplazar(&g));
    type Refrescar = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
    let refrescar: Refrescar = Rc::new(RefCell::new(None));
    let r: Rc<dyn Fn()> = Rc::new({
        let g = g.clone();
        let estado = estado.clone();
        let buscar = buscar.clone();
        let debil = Rc::downgrade(&refrescar);
        move || {
            limpiar(&g);
            let l = match biblioteca::cargar(&biblioteca::ruta_datos()) {
                Ok(l) => l,
                Err(e) => {
                    estado.set_label(&e);
                    return;
                }
            };
            let filtro = buscar.text().to_lowercase();
            let total = l.entradas.len();
            let descargadas = l.entradas.iter().filter(|e| galeria::descargado(e)).count();
            estado.set_label(&format!("{total} guardados · {descargadas} descargados"));
            if total == 0 {
                let c = caja_tarjeta();
                cabecera(
                    &c,
                    "folder-download-symbolic",
                    "Tu biblioteca está vacía",
                    "Abre Explorar y guarda los proyectos que te interesen.",
                );
                g.insert(&c, -1);
            }
            for e in l.entradas.into_iter().filter(|e| {
                format!("{} {}", e.nombre, e.url)
                    .to_lowercase()
                    .contains(&filtro)
            }) {
                let c = caja_tarjeta();
                let disponible = galeria::descargado(&e);
                cabecera(
                    &c,
                    if disponible {
                        "folder-symbolic"
                    } else {
                        "folder-download-symbolic"
                    },
                    &e.nombre,
                    if disponible {
                        "Descargado · sin activar"
                    } else if gea::origen::repositorio(&e.url).is_ok() {
                        "Guardado · disponible para descargar"
                    } else {
                        "Guardado · instalación externa"
                    },
                );
                // Solamente imágenes reales de repositorios descargados, no miniaturas inventadas.
                if disponible {
                    if let Ok(ruta) = galeria::repo(&e) {
                        if let Some(img) = galeria::captura(&ruta) {
                            let foto = gtk4::Picture::for_filename(img);
                            foto.set_height_request(135);
                            foto.set_can_shrink(true);
                            c.append(&foto);
                        }
                    }
                }
                c.append(&gtk4::LinkButton::with_label(
                    &e.url,
                    "Ver publicación original",
                ));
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
                if disponible {
                    let diagnostico=boton("Componentes");
                    let entrada=e.clone();
                    diagnostico.connect_clicked(move|b|{
                        let b=b.clone();let entrada=entrada.clone();
                        fondo(move||galeria::repo(&entrada).and_then(|p|gea::componentes::analizar(&p)),move|r|{
                            let l=gea::idioma::Idioma::desde(&gea::idioma::cargar_ajustes().idioma).unwrap_or_default();
                            match r{Ok(i)=>mensaje(&b,"Componentes del tema",&i.texto(l)),Err(e)=>mensaje(&b,"No se pudo analizar",&e)}
                        });
                    });
                    c.append(&diagnostico);
                    let aplicar = boton("Revisar y aplicar");
                    aplicar.add_css_class("suggested-action");
                    let entrada = e.clone();
                    aplicar.connect_clicked(move |b| plan_dialog(b, &entrada));
                    fila.append(&aplicar);
                } else if gea::origen::repositorio(&e.url).is_ok() {
                    let descargar = boton("Descargar");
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
                    let b=boton("Revisar instalación");let u=e.url.clone();let estado2=estado.clone();
                    b.connect_clicked(move|b|flatpak_dialog(b,u.clone(),estado2.clone()));fila.append(&b);
                }
                c.append(&fila);
                g.insert(&c, -1);
            }
        }
    });
    *refrescar.borrow_mut() = Some(r.clone());
    let rr = r.clone();
    buscar.connect_changed(move |_| rr());
    let rr = r.clone();
    actualizar.connect_clicked(move |_| rr());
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
        .title("Copias de seguridad")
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

fn flatpak_dialog(b:&Button,url:String,estado:Label){
    b.set_sensitive(false);estado.set_label("Consultando referencia y permisos de Flathub…");
    let b=b.clone();
    fondo(move||gea::paquetes::revisar(&url),move|r|{
        b.set_sensitive(true);
        let plan=match r{Ok(p)=>p,Err(e)=>{estado.set_label(&e);return;}};
        let d=gtk4::Dialog::builder().title("Revisar instalación Flatpak").modal(true).default_width(670).default_height(530).build();
        if let Some(w)=b.root().and_then(|r|r.downcast::<gtk4::Window>().ok()){d.set_transient_for(Some(&w));}
        d.add_button("Cancelar",gtk4::ResponseType::Cancel);
        let aplicar=d.add_button("Instalar para mi usuario",gtk4::ResponseType::Apply);aplicar.add_css_class("suggested-action");aplicar.set_sensitive(false);
        let c=GBox::new(Orientation::Vertical,12);
        c.set_margin_top(18);c.set_margin_bottom(18);c.set_margin_start(20);c.set_margin_end(20);
        c.append(&texto(&format!("{} · Flathub oficial
{}
Se descargarán la aplicación y sus dependencias. Sin sudo, sin iniciar la aplicación.",plan.id,plan.referencia)));
        let v=gtk4::TextView::builder().editable(false).monospace(true).wrap_mode(gtk4::WrapMode::WordChar).build();
        v.buffer().set_text(&plan.metadatos);c.append(&desplazar(&v));
        let acepta=CheckButton::with_label("He revisado los permisos de la aplicación y autorizo su instalación.");
        c.append(&acepta);
        let a=aplicar.clone();acepta.connect_toggled(move|c|a.set_sensitive(c.is_active()));
        d.content_area().append(&c);let estado=estado.clone();
        let en_curso=Cell::new(false);
        d.connect_response(move|d,r|{
            if en_curso.get(){return}
            if r!=gtk4::ResponseType::Apply{d.close();return;}
            if !acepta.is_active(){return}
            en_curso.set(true);
            d.close();estado.set_label("Instalando mediante Flatpak…");
            let plan=plan.clone();let estado=estado.clone();let boton=b.clone();boton.set_sensitive(false);
            fondo(move||gea::paquetes::instalar(&plan),move|res|{boton.set_sensitive(true);estado.set_label(&res.unwrap_or_else(|e|e));});
        });
        d.present();
    });
}

fn fuentes_dialog(b: &Button, actualizar: Rc<dyn Fn()>) {
    let d = gtk4::Dialog::builder()
        .title("Fuentes de la comunidad")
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

pub fn explorar_ui() -> GBox {
    let p = pagina(
        "Explorar",
        "Encuentra dotfiles, escritorios, temas y complementos de la comunidad.",
    );
    let fila = GBox::new(Orientation::Horizontal, 8);
    let mut etiquetas = vec!["Todas las categorías"];
    etiquetas.extend(explorador::CATEGORIAS.iter().map(|(_, n, _)| *n));
    let categoria = DropDown::from_strings(&etiquetas);
    let filtro = Entry::builder()
        .placeholder_text("Buscar por nombre, tema…")
        .hexpand(true)
        .build();
    if std::env::args().any(|a|a=="--dolphin"){
        if let Some(i)=explorador::CATEGORIAS.iter().position(|(id,_,_)|*id=="dolphin"){categoria.set_selected(i as u32+1);}
    }
    let barrer = boton("Buscar en plataformas");
    barrer.add_css_class("suggested-action");
    fila.append(&categoria);
    fila.append(&filtro);
    fila.append(&barrer);
    p.append(&fila);
    let f2 = GBox::new(Orientation::Horizontal, 8);
    let licencia = CheckButton::with_label("Solo licencia declarada");
    licencia.set_active(false);
    f2.append(&licencia);
    let mut fuentes = vec!["Todas las fuentes"];
    fuentes.extend(gea::proveedores::FUENTES.iter().map(|f| f.nombre()));
    fuentes.push("Otras comunidades");
    let fuente = DropDown::from_strings(&fuentes);
    f2.append(&fuente);
    let boton_fuentes = boton("Fuentes e importar catálogo");
    f2.append(&boton_fuentes);
    p.append(&f2);
    let estado = secundario("");
    p.append(&estado);
    let g = grilla();
    p.append(&desplazar(&g));
    let pagina = Rc::new(Cell::new(0usize));
    let navegacion = GBox::new(Orientation::Horizontal, 8);
    let anterior = boton("Anterior");
    let siguiente = boton("Siguiente");
    let contador = secundario("");
    contador.set_hexpand(true);
    navegacion.append(&anterior);
    navegacion.append(&contador);
    navegacion.append(&siguiente);
    p.append(&navegacion);
    let mut inicial = explorador::cargar(&explorador::ruta()).unwrap_or_default();
    for s in gea::catalogo::cargar() {
        let cand = gea::catalogo::a_candidato(&s);
        let clave = gea::origen::identidad_enlace(&cand.url).unwrap_or_else(|| cand.id.clone());
        inicial.fichas.entry(clave).or_insert(explorador::Ficha {
            candidato: cand,
            categorias: vec!["shells".into()],
            ultima_vez: 0,
        });
    }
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
                            let texto=format!("{} {}",f.candidato.nombre_completo,f.candidato.descripcion).to_lowercase();
                            texto_filtro.split_whitespace().all(|palabra|texto.contains(palabra))
                        }
                })
                .collect::<Vec<_>>();
            // Las descargas, votos y estrellas no son magnitudes comparables entre fuentes.
            // Ordenar por popularidad solo cuando se elige una fuente concreta; en el catálogo
            // general aparecen primero las fichas actualizadas recientemente.
            if elegida.is_some(){fichas.sort_by_key(|f|std::cmp::Reverse(f.candidato.estrellas));}
            else {fichas.sort_by_key(|f|std::cmp::Reverse(f.ultima_vez));}
            let total = fichas.len();
            let actual = pagina.get().min(total.saturating_sub(1) / 20);
            pagina.set(actual);
            contador.set_label(&format!(
                "{total} resultados · página {} de {}",
                actual + 1,
                total.div_ceil(20).max(1)
            ));
            anterior.set_sensitive(actual > 0);
            siguiente.set_sensitive((actual + 1) * 20 < total);
            if total == 0 {
                let c = caja_tarjeta();
                cabecera(
                    &c,
                    "system-search-symbolic",
                    "No hay resultados todavía",
                    "Inicia una barrida en esta categoría o cambia los filtros.",
                );
                g.insert(&c, -1);
            }
            for f in fichas.into_iter().skip(actual * 20).take(20) {
                let c = caja_tarjeta();
                let cand = &f.candidato;
                let categoria = f
                    .categorias
                    .iter()
                    .filter_map(|k| {
                        explorador::CATEGORIAS
                            .iter()
                            .find(|(id, _, _)| id == k)
                            .map(|(_, n, _)| *n)
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                cabecera(
                    &c,
                    "package-x-generic-symbolic",
                    &cand.nombre_completo,
                    &format!("{} · {}", gea::origen::etiqueta(&cand.url), categoria),
                );
                let desc = texto(&cand.descripcion);
                desc.set_lines(3);
                desc.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                c.append(&desc);
                c.append(&secundario(&format!(
                    "{} {}  ·  {}",
                    gea::proveedores::fuente_url(&cand.url).map(|p|p.indicador()).unwrap_or("Popularidad no verificada"),
                    cand.estrellas,
                    cand.licencia.as_deref().unwrap_or("Sin licencia declarada")
                )));
                let acciones = GBox::new(Orientation::Horizontal, 6);
                let guardar = boton("Guardar");
                let descargar = boton("Descargar");
                descargar.add_css_class("suggested-action");
                let descargable = gea::origen::repositorio(&cand.url).is_ok();
                let flatpak=gea::paquetes::id_flathub(&cand.url).is_some();
                if flatpak {descargar.set_label("Revisar instalación");}
                else if !descargable {descargar.set_label("Abrir publicación");}
                let url = cand.url.clone();
                let estado2 = estado.clone();
                guardar.connect_clicked(move |b| match galeria::guardar_url(&url, true) {
                    Ok(_) => {
                        b.set_label("Guardado");
                        b.set_sensitive(false);
                        estado2.set_label("Añadido a Mi biblioteca");
                    }
                    Err(e) => estado2.set_label(&e),
                });
                let url = cand.url.clone();
                let estado2 = estado.clone();
                descargar.connect_clicked(move |b| {
                    if descargable {
                        descargar_en(b, url.clone(), estado2.clone(), Rc::new(|| {}));
                    } else if flatpak {
                        flatpak_dialog(b,url.clone(),estado2.clone());
                    } else {
                        let _ = gtk4::gio::AppInfo::launch_default_for_uri(
                            &url,
                            None::<&gtk4::gio::AppLaunchContext>,
                        );
                    }
                });
                acciones.append(&guardar);
                acciones.append(&descargar);
                c.append(&acciones);
                c.append(&gtk4::LinkButton::with_label(&cand.url, "Ver proyecto"));
                g.insert(&c, -1);
            }
        }
    });
    let recargar: Rc<dyn Fn()> = Rc::new({
        let cache = cache.clone();
        let pintar = pintar.clone();
        let estado = estado.clone();
        move || match explorador::cargar(&explorador::ruta()) {
            Ok(e) => {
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
            estado.set_label("Buscando proyectos en las fuentes seleccionadas…");
            let id = explorador::CATEGORIAS
                .get(categoria.selected().wrapping_sub(1) as usize)
                .map(|(k, _, _)| k.to_string());
            let b = b.clone();
            let estado = estado.clone();
            let p = p.clone();
            let consulta=filtro.text().trim().to_owned();
            fondo(
                move || if consulta.is_empty(){explorador::actualizar(id.as_deref(), origen)}else{explorador::buscar_texto(&consulta,id.as_deref(),origen)},
                move |r| {
                    b.set_sensitive(true);
                    estado.set_label(&match r {
                        Ok(r) => format!(
                            "{} proyectos nuevos · {} búsquedas{}",
                            r.nuevos,
                            r.consultadas,
                            r.aviso.map(|a| format!(" · {a}")).unwrap_or_default()
                        ),
                        Err(e) => e,
                    });
                    p();
                },
            );
        }
    });
    let scan = escanear.clone();
    barrer.connect_clicked(move |_| scan());
    let scan=escanear.clone();filtro.connect_activate(move |_|scan());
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
