//! Gea: interfaz GTK4. Cinco pantallas con datos reales de la biblioteca, el buscador y el
//! catálogo de modelos. `--smoke` construye la ventana sin mostrarla (comprobación rápida).

mod ui_apariencia;
mod ui_avanzado;
mod ui_componentes;
mod ui_cursores;
mod ui_estilo;
mod ui_fondos;
mod ui_ia;
mod ui_personalizar;
mod ui_personalizar_extra;
mod ui_tienda;
mod ui_unixporn;

use gea::biblioteca;
use gea::modelos;
use gtk4::prelude::*;
use gtk4::{
    glib, Application, ApplicationWindow, Box as GBox, Button, Label, ListBox, ListBoxRow,
    Orientation, ScrolledWindow, SelectionMode, Stack, StackSidebar, Switch,
};
use std::rc::Rc;

fn etiqueta(texto: &str) -> Label {
    Label::builder().label(texto).xalign(0.0).wrap(true).build()
}

fn pagina(titulo: &str) -> GBox {
    let caja = GBox::new(Orientation::Vertical, 12);
    caja.set_margin_top(16);
    caja.set_margin_bottom(16);
    caja.set_margin_start(16);
    caja.set_margin_end(16);
    let t = etiqueta(titulo);
    t.add_css_class("title-2");
    caja.append(&t);
    caja
}

fn lista() -> ListBox {
    let lb = ListBox::new();
    lb.set_selection_mode(SelectionMode::None);
    lb.add_css_class("boxed-list");
    lb
}

fn fila(texto: &str) -> ListBoxRow {
    let r = ListBoxRow::new();
    r.set_child(Some(&etiqueta(texto)));
    r
}

fn fila_con_interruptor(texto: &str, activo: bool) -> ListBoxRow {
    let r = ListBoxRow::new();
    let caja = GBox::new(Orientation::Horizontal, 12);
    caja.set_margin_top(8);
    caja.set_margin_bottom(8);
    caja.set_margin_start(12);
    caja.set_margin_end(12);
    let l = etiqueta(texto);
    l.set_hexpand(true);
    let sw = Switch::new();
    sw.set_active(activo);
    sw.set_valign(gtk4::Align::Center);
    caja.append(&l);
    caja.append(&sw);
    r.set_child(Some(&caja));
    r
}

fn con_scroll(hijo: &impl IsA<gtk4::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder().child(hijo).vexpand(true).build()
}

fn pagina_rotacion() -> GBox {
    let p = pagina(gea::idioma::tr("sys.rotacion_titulo"));
    p.append(&fila_suelta("Rotar escritorio al iniciar sesión", false));
    let aviso = etiqueta("No se cambia si hay un juego abierto.");
    p.append(&aviso);
    let lib = biblioteca::cargar(&biblioteca::ruta_datos()).unwrap_or_default();
    let siguiente = lib
        .siguiente()
        .map(|e| format!("Siguiente al reiniciar: {}", e.nombre))
        .unwrap_or_else(|| "Sin escritorios verificados para rotar.".into());
    p.append(&etiqueta(&siguiente));
    let lb = lista();
    for e in lib.entradas.iter().filter(|e| e.verificado) {
        lb.append(&fila(&e.nombre));
    }
    p.append(&con_scroll(&lb));
    p
}

/// Fila con interruptor sin estado guardado todavía.
fn fila_suelta(texto: &str, activo: bool) -> ListBox {
    let lb = lista();
    lb.append(&fila_con_interruptor(texto, activo));
    lb
}

fn pagina_widgets() -> GBox {
    let p = pagina("Widgets");
    p.append(&etiqueta("Todos los widgets vienen apagados de fábrica."));
    let lb = lista();
    lb.append(&fila_con_interruptor("Horario (widget de Gea)", false));
    lb.append(&fila_con_interruptor(
        "Preguntar a Gemini (pendiente: falta la clave)",
        false,
    ));
    p.append(&con_scroll(&lb));
    p
}

use gea::sistema::{self, AjustesSistema};

fn guardar_sistema(a: &AjustesSistema, estado: &Label) {
    if let Err(e) = sistema::guardar(a) {
        estado.set_label(&format!("Error: {e}"));
    } else {
        estado.set_label(gea::idioma::tr("cfg.guardados"));
    }
}

fn pagina_opciones() -> GBox {
    let p = pagina(gea::idioma::tr("sys.configuracion"));
    let estado = etiqueta(gea::idioma::tr("cfg.esenciales"));
    estado.add_css_class("dim-label");

    let sys = Rc::new(std::cell::RefCell::new(sistema::cargar()));
    let esenciales = GBox::new(Orientation::Vertical, 10);
    esenciales.add_css_class("gea-card");
    let t_es = etiqueta(gea::idioma::tr("cfg.uso_diario"));
    t_es.add_css_class("gea-card-title");
    esenciales.append(&t_es);

    let fila_idioma = GBox::new(Orientation::Horizontal, 12);
    let l_idioma = etiqueta(gea::idioma::dos("Idioma", "Language"));
    l_idioma.set_hexpand(true);
    fila_idioma.append(&l_idioma);
    // Portugués y francés solo están en el diagnóstico de componentes.
    let idiomas: Vec<gea::idioma::Idioma> = gea::idioma::Idioma::TODOS
        .into_iter()
        .filter(|i| !matches!(i, gea::idioma::Idioma::Pt | gea::idioma::Idioma::Fr))
        .collect();
    let nombres: Vec<&str> = idiomas.iter().map(|i| i.nombre()).collect();
    let selector = gtk4::DropDown::from_strings(&nombres);
    let actual = gea::idioma::idioma_interfaz();
    selector.set_selected(idiomas.iter().position(|i| *i == actual).unwrap_or(0) as u32);
    let e_idioma = estado.clone();
    selector.connect_selected_notify(move |s| {
        if let Some(i) = idiomas.get(s.selected() as usize) {
            e_idioma.set_label(&match gea::idioma::guardar_idioma(*i) {
                Ok(()) => gea::idioma::dos(
                    "Idioma guardado. Cierra y vuelve a abrir Gea para verlo.",
                    "Language saved. Close and reopen Gea to see it.",
                )
                .to_string(),
                Err(e) => e,
            });
        }
    });
    fila_idioma.append(&selector);
    esenciales.append(&fila_idioma);

    let lb_es = lista();
    let sw_hw_row = fila_con_interruptor(gea::idioma::tr("cfg.hw"), sys.borrow().proteger_hardware);
    if let Some(sw) = sw_hw_row
        .child()
        .and_then(|c| c.last_child())
        .and_then(|w| w.downcast::<Switch>().ok())
    {
        let s = sys.clone();
        let e = estado.clone();
        sw.connect_state_set(move |_, val| {
            s.borrow_mut().proteger_hardware = val;
            guardar_sistema(&s.borrow(), &e);
            gtk4::glib::Propagation::Proceed
        });
    }
    lb_es.append(&sw_hw_row);

    let sw_juego_row = fila_con_interruptor(
        gea::idioma::tr("cfg.pausa_juegos"),
        sys.borrow().pausa_juegos,
    );
    if let Some(sw) = sw_juego_row
        .child()
        .and_then(|c| c.last_child())
        .and_then(|w| w.downcast::<Switch>().ok())
    {
        let s = sys.clone();
        let e = estado.clone();
        sw.connect_state_set(move |_, val| {
            s.borrow_mut().pausa_juegos = val;
            guardar_sistema(&s.borrow(), &e);
            gtk4::glib::Propagation::Proceed
        });
    }
    lb_es.append(&sw_juego_row);

    let sw_perf_row = fila_con_interruptor(
        gea::idioma::tr("cfg.modo_rendimiento"),
        sys.borrow().modo_rendimiento_juegos,
    );
    if let Some(sw) = sw_perf_row
        .child()
        .and_then(|c| c.last_child())
        .and_then(|w| w.downcast::<Switch>().ok())
    {
        let s = sys.clone();
        let e = estado.clone();
        sw.connect_state_set(move |_, val| {
            s.borrow_mut().modo_rendimiento_juegos = val;
            guardar_sistema(&s.borrow(), &e);
            gtk4::glib::Propagation::Proceed
        });
    }
    lb_es.append(&sw_perf_row);

    let fila_rb = GBox::new(Orientation::Horizontal, 12);
    fila_rb.set_margin_top(8);
    fila_rb.set_margin_bottom(8);
    fila_rb.set_margin_start(12);
    fila_rb.set_margin_end(12);
    let lbl_rb = etiqueta(gea::idioma::tr("cfg.rollback_seg"));
    lbl_rb.set_hexpand(true);
    let adj_rb = gtk4::Adjustment::new(
        sys.borrow().rollback_segundos as f64,
        10.0,
        120.0,
        5.0,
        10.0,
        0.0,
    );
    let spin_rb = gtk4::SpinButton::new(Some(&adj_rb), 5.0, 0);
    {
        let s = sys.clone();
        let e = estado.clone();
        spin_rb.connect_value_changed(move |sp| {
            s.borrow_mut().rollback_segundos = sp.value().round() as u64;
            guardar_sistema(&s.borrow(), &e);
        });
    }
    fila_rb.append(&lbl_rb);
    fila_rb.append(&spin_rb);
    let row_rb = ListBoxRow::new();
    row_rb.set_child(Some(&fila_rb));
    lb_es.append(&row_rb);
    esenciales.append(&lb_es);

    let btn_limpiar = Button::with_label(gea::idioma::tr("cfg.limpiar_cache"));
    {
        let e = estado.clone();
        btn_limpiar.connect_clicked(move |_| {
            match gea::previews::limpiar_cache(&gea::rutas::dir_cache()) {
                Ok(n) => e.set_label(&format!("Caché limpia ({n} miniaturas eliminadas).")),
                Err(err) => e.set_label(&format!("No se pudo limpiar caché: {err}")),
            }
        });
    }
    esenciales.append(&btn_limpiar);
    esenciales.append(&estado);
    p.append(&esenciales);

    let expander = gtk4::Expander::new(Some(gea::idioma::tr("cfg.clip_expander")));
    expander.set_expanded(false);
    let caja_clip = GBox::new(Orientation::Vertical, 8);
    caja_clip.set_margin_top(8);
    caja_clip.append(&etiqueta(
        "Modelos de reconocimiento de imágenes. Cada uno tiene su propia licencia. \
         Nada se descarga hasta que confirmes.",
    ));
    let lb = lista();
    for m in modelos::CATALOGO {
        let aviso = m.aviso.map(|a| format!("\n{a}")).unwrap_or_default();
        lb.append(&fila(&format!(
            "{}\n{}\nTamaño: {} · Licencia: {}{}",
            m.nombre, m.descripcion, m.tamano, m.licencia, aviso
        )));
    }
    caja_clip.append(&con_scroll(&lb));
    caja_clip.append(&fila_suelta("Usar reconocimiento de imágenes", false));
    expander.set_child(Some(&caja_clip));
    p.append(&expander);

    let acerca = GBox::new(Orientation::Vertical, 8);
    acerca.add_css_class("gea-card");
    let t_acerca = etiqueta("Acerca de Gea");
    t_acerca.add_css_class("gea-card-title");
    acerca.append(&t_acerca);
    acerca.append(&etiqueta(&format!(
        "Gea {} · Creado por pilahito · Licencia GPL-3.0-only",
        env!("CARGO_PKG_VERSION")
    )));
    let enlaces = GBox::new(Orientation::Horizontal, 8);
    let web = gtk4::LinkButton::with_label("https://pilahito.org", "pilahito.org");
    let github = gtk4::LinkButton::with_label("https://github.com/pilahito", "github.com/pilahito");
    let btn_acerca = Button::with_label(gea::idioma::tr("main.acerca_de"));
    btn_acerca.connect_clicked(|b| {
        let dialog = gtk4::AboutDialog::builder()
            .program_name("Gea")
            .version(env!("CARGO_PKG_VERSION"))
            .comments("Gestor visual y reversible de escritorios y dotfiles para Linux.")
            .website("https://pilahito.org")
            .website_label("pilahito.org")
            .authors(vec!["pilahito".to_string()])
            .license_type(gtk4::License::Gpl30Only)
            .modal(true)
            .build();
        dialog.add_credit_section(
            "GitHub",
            &[
                "https://github.com/pilahito",
                "https://github.com/pilahito/gea",
            ],
        );
        if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
            dialog.set_transient_for(Some(&w));
        }
        dialog.present();
    });
    enlaces.append(&web);
    enlaces.append(&github);
    enlaces.append(&btn_acerca);
    acerca.append(&enlaces);
    p.append(&acerca);
    p.append(&ui_avanzado::bloque_opciones_avanzadas());
    p
}

/// Analiza una carpeta local o descarga un repositorio sin ejecutar su código.
fn pagina_importar() -> GBox {
    let p = pagina(gea::idioma::tr("sys.importar_titulo"));
    p.append(&etiqueta("Pega un repositorio público de GitHub, GitLab o Codeberg, o indica una carpeta local. Los enlaces a otras comunidades se guardan sin instalar."));
    let ruta = gtk4::Entry::builder()
        .placeholder_text(gea::idioma::tr("main.enlace_hint"))
        .hexpand(true)
        .build();
    let boton = Button::with_label(gea::idioma::tr("main.analizar"));
    boton.add_css_class("suggested-action");
    let fila = GBox::new(Orientation::Horizontal, 8);
    fila.append(&ruta);
    fila.append(&boton);
    p.append(&fila);
    let salida = gtk4::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk4::WrapMode::WordChar)
        .build();
    salida.buffer().set_text("Los resultados de compatibilidad aparecerán aquí. No se activarán dotfiles automáticamente.");
    p.append(&con_scroll(&salida));
    boton.connect_clicked(move |b| {
        let valor = ruta.text().trim().to_string();
        if valor.is_empty() {
            salida.buffer().set_text("Introduce un enlace o una ruta.");
            return;
        }
        b.set_sensitive(false);
        salida.buffer().set_text("Analizando…");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let resultado = if valor.starts_with("https://") {
                gea::inspeccion::importar_url(&valor)
            } else {
                gea::inspeccion::informe(std::path::Path::new(&valor))
            };
            let _ = tx.send(resultado);
        });
        let boton = b.clone();
        let salida = salida.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            match rx.try_recv() {
                Ok(Ok(t)) => {
                    salida.buffer().set_text(&t);
                    boton.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    salida.buffer().set_text(&format!("Error: {e}"));
                    boton.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    salida.buffer().set_text("La operación se interrumpió.");
                    boton.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            }
        });
    });
    p
}

/// El gestor no dibuja decoraciones sobre clientes Wayland ajenos. Opera sobre la ventana elegida.
fn pagina_ventanas() -> GBox {
    let p = pagina(gea::idioma::tr("sys.ventanas"));
    p.append(&etiqueta("Carga controles para las ventanas abiertas, incluidas las que no traen sus propios botones. No se dibujan encima de otras aplicaciones."));
    let estado = etiqueta("");
    let actualizar = Button::with_label(gea::idioma::tr("main.cargar_controles"));
    let lb = lista();
    let refrescar: Rc<dyn Fn()> = Rc::new({
        let lb = lb.clone();
        let estado = estado.clone();
        move || {
            while let Some(hijo) = lb.first_child() {
                lb.remove(&hijo);
            }
            match gea::ventanas::listar() {
                Err(e) => estado.set_label(&e),
                Ok(ventanas) => {
                    estado.set_label(&format!(
                        "{} ventanas detectadas · las minimizadas permanecen abiertas",
                        ventanas.len()
                    ));
                    for v in ventanas.into_iter().filter(|v| v.pid != std::process::id()) {
                        let caja = GBox::new(Orientation::Horizontal, 8);
                        caja.set_margin_top(6);
                        caja.set_margin_bottom(6);
                        caja.set_margin_start(10);
                        caja.set_margin_end(10);
                        let texto = etiqueta(&format!(
                            "{}\n{}{}",
                            v.class,
                            v.title,
                            if v.minimizada() { " · Minimizada" } else { "" }
                        ));
                        texto.set_hexpand(true);
                        caja.append(&texto);
                        use gea::ventanas::Accion::*;
                        let acciones = if v.minimizada() {
                            vec![("Restaurar", Restaurar)]
                        } else {
                            vec![("−", Minimizar), ("□", Maximizar), ("✕", Cerrar)]
                        };
                        if !v.minimizada() {
                            for (simbolo, derecha) in [("←", false), ("→", true)] {
                                let b = Button::with_label(simbolo);
                                b.set_tooltip_text(Some(if derecha {
                                    "Mover al monitor derecho"
                                } else {
                                    "Mover al monitor izquierdo"
                                }));
                                let (dir, estado) = (v.address.clone(), estado.clone());
                                b.connect_clicked(move |_| {
                                    match gea::ventanas::mover_monitor(&dir, derecha) {
                                        Ok(()) => estado
                                            .set_label(gea::idioma::tr("main.ventana_enviada")),
                                        Err(e) => estado.set_label(&e),
                                    }
                                });
                                caja.append(&b);
                            }
                        }
                        for (nombre, accion) in acciones {
                            let boton = Button::with_label(nombre);
                            boton.set_tooltip_text(Some(match accion {
                                Minimizar => "Minimizar",
                                Restaurar => "Restaurar al escritorio activo",
                                Maximizar => "Maximizar / restaurar",
                                Cerrar => "Cerrar ventana",
                            }));
                            let direccion = v.address.clone();
                            let estado = estado.clone();
                            boton.connect_clicked(move |_| {
                                match gea::ventanas::ejecutar(&direccion, accion) {
                                    Ok(()) => {
                                        estado.set_label(gea::idioma::tr("main.solicitud_enviada"))
                                    }
                                    Err(e) => estado.set_label(&e),
                                }
                            });
                            caja.append(&boton);
                        }
                        let fila = ListBoxRow::new();
                        fila.set_child(Some(&caja));
                        lb.append(&fila);
                    }
                }
            }
        }
    });
    let r = refrescar.clone();
    actualizar.connect_clicked(move |_| r());
    p.append(&actualizar);
    p.append(&estado);
    p.append(&con_scroll(&lb));
    let r = refrescar.clone();
    p.connect_map(move |_| {
        if gea::ventanas::disponible() {
            r();
        }
    });
    estado.set_label(if gea::ventanas::disponible() {
        "Pulsa Actualizar para ver las ventanas."
    } else {
        "Adaptador no disponible en esta sesión. No se enviará ningún comando."
    });
    p
}

fn pagina_hardware() -> GBox {
    let p = pagina(gea::idioma::tr("sys.hardware_titulo"));
    let dir_hw = gea::hardware::dir_hardware();
    p.append(&etiqueta(&format!(
        "Perfiles protegidos en {}. Los monitores, teclado/input y variables env/GPU nunca se sobrescriben al cambiar de escritorio.",
        dir_hw.display()
    )));
    let estado = etiqueta("Sin acciones ejecutadas en esta sesión.");
    estado.add_css_class("dim-label");
    let fila = GBox::new(Orientation::Horizontal, 8);
    let capturar = Button::with_label(gea::idioma::tr("main.capturar_perfil"));
    capturar.add_css_class("suggested-action");
    let actualizar = Button::with_label(gea::idioma::tr("main.recapturar"));
    fila.append(&capturar);
    fila.append(&actualizar);
    p.append(&fila);
    p.append(&estado);

    let capturar_fn = |forzar: bool, est: &Label| {
        let cfg = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty() && std::path::Path::new(v).is_absolute())
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            });
        let Some(cfg) = cfg else {
            est.set_label(gea::idioma::tr("main.sin_config"));
            return;
        };
        match gea::hardware::capturar_hardware(&cfg, &gea::hardware::dir_hardware(), forzar) {
            Ok(r) if r.escrito => est.set_label(&format!(
                "Perfil guardado en {} ({} líneas extraídas).",
                r.archivo_perfil.display(),
                r.lineas_extraidas
            )),
            Ok(r) => est.set_label(&format!(
                "Ya existía {} (no se sobrescribió; usa Recapturar para actualizar).",
                r.archivo_perfil.display()
            )),
            Err(e) => est.set_label(&format!("No se pudo capturar: {e}")),
        }
    };

    let e1 = estado.clone();
    capturar.connect_clicked(move |_| capturar_fn(false, &e1));
    actualizar.connect_clicked(move |_| capturar_fn(true, &estado));
    p
}

fn pagina_sistema() -> (GBox, Stack) {
    let raiz = GBox::new(Orientation::Vertical, 10);
    raiz.set_margin_top(12);
    let sub = Stack::new();
    sub.set_vexpand(true);
    sub.set_hexpand(true);
    let switcher = gtk4::StackSwitcher::new();
    switcher.set_stack(Some(&sub));
    switcher.set_halign(gtk4::Align::Start);
    switcher.set_margin_start(24);
    switcher.set_margin_end(24);
    let sw_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .child(&switcher)
        .build();

    sub.add_titled(
        &pagina_opciones(),
        Some("opciones"),
        gea::idioma::tr("sys.configuracion"),
    );
    sub.add_titled(
        &pagina_hardware(),
        Some("hardware"),
        gea::idioma::tr("sys.hardware"),
    );
    sub.add_titled(
        &pagina_importar(),
        Some("importar"),
        gea::idioma::tr("sys.importar"),
    );
    sub.add_titled(
        &pagina_ventanas(),
        Some("ventanas"),
        gea::idioma::tr("sys.ventanas"),
    );
    sub.add_titled(
        &ui_componentes::crear(),
        Some("componentes"),
        gea::idioma::tr("sys.componentes"),
    );
    sub.add_titled(
        &pagina_rotacion(),
        Some("rotacion"),
        gea::idioma::tr("sys.rotacion"),
    );
    sub.add_titled(
        &pagina_widgets(),
        Some("widgets"),
        gea::idioma::tr("sys.widgets"),
    );
    sub.add_titled(
        &ui_ia::construir_panel_ia_local(),
        Some("ia_local"),
        "IA local",
    );

    raiz.append(&sw_scroll);
    raiz.append(&sub);
    (raiz, sub)
}

fn construir(app: &Application) -> ApplicationWindow {
    let (_proveedor, apariencia, aplicar_imagen_paleta) = ui_apariencia::crear();
    let vortex_prov = ui_estilo::crear_proveedor_vortex();
    let camaleon_activo = std::rc::Rc::new(std::cell::Cell::new(false));
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_hhomogeneous(false);
    stack.set_vhomogeneous(false);
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_transition_duration(200);

    let psub_ref: std::rc::Rc<std::cell::RefCell<Option<Stack>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    let on_extraer_paleta: Rc<dyn Fn(std::path::PathBuf)> = Rc::new({
        let stack = stack.clone();
        let psub_ref = psub_ref.clone();
        let aplicar = aplicar_imagen_paleta;
        let prov = vortex_prov.clone();
        let cam = camaleon_activo.clone();
        move |ruta_img| {
            aplicar(ruta_img);
            if cam.get() {
                ui_estilo::aplicar_css_vortex(&prov, &ui_estilo::TemaVortex::camaleon_actual());
            }
            stack.set_visible_child_name("personalizar");
            if let Some(psub) = psub_ref.borrow().as_ref() {
                psub.set_visible_child_name("colores");
            }
        }
    });

    let (personalizar_ui, personalizar_sub) = ui_personalizar::crear(apariencia);
    *psub_ref.borrow_mut() = Some(personalizar_sub);
    let fondos_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .hexpand(true)
        .child(&ui_fondos::panel_fondos_con_paleta(Some(
            on_extraer_paleta.clone(),
        )))
        .build();
    let (sistema_ui, sistema_sub) = pagina_sistema();

    stack.add_titled(
        &ui_tienda::explorar_ui_con_paleta(on_extraer_paleta),
        Some("catalogo"),
        gea::idioma::tr("tab.catalogo"),
    );
    stack.add_titled(
        &ui_tienda::biblioteca_ui(),
        Some("biblioteca"),
        gea::idioma::tr("tab.biblioteca"),
    );
    stack.add_titled(
        &fondos_scroll,
        Some("fondos"),
        gea::idioma::tr("tab.fondos"),
    );
    stack.add_titled(
        &personalizar_ui,
        Some("personalizar"),
        gea::idioma::tr("tab.personalizar"),
    );
    stack.add_titled(&sistema_ui, Some("sistema"), gea::idioma::tr("tab.sistema"));

    if std::env::args().any(|a| a == "--fondos") {
        stack.set_visible_child_name("fondos");
    }

    if std::env::args().any(|a| a == "--explorar") {
        stack.set_visible_child_name("catalogo");
    }
    if std::env::args().any(|a| a == "--apariencia") {
        stack.set_visible_child_name("personalizar");
    }
    if std::env::args().any(|a| a == "--componentes") {
        stack.set_visible_child_name("sistema");
        sistema_sub.set_visible_child_name("componentes");
    }
    if std::env::args().any(|a| a == "--ventanas") {
        stack.set_visible_child_name("sistema");
        sistema_sub.set_visible_child_name("ventanas");
    }
    let barra = GBox::new(Orientation::Vertical, 0);
    barra.add_css_class("gea-navigation");
    barra.add_css_class("gea-sidebar");
    barra.set_width_request(196);
    let marca = etiqueta("GEA");
    marca.add_css_class("gea-brand");
    barra.append(&marca);
    let menu = StackSidebar::new();
    menu.set_stack(&stack);
    menu.set_vexpand(true);
    barra.append(&menu);
    let sistema = etiqueta(gea::idioma::tr("app.pie"));
    sistema.add_css_class("gea-sidebar-foot");
    barra.append(&sistema);

    let raiz = GBox::new(Orientation::Horizontal, 0);
    // En mosaico el compositor puede asignar menos espacio del mínimo del contenido.
    // El desplazamiento pertenece al cuerpo, nunca a la barra de controles.
    let nav_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .child(&barra)
        .build();
    let cuerpo = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .propagate_natural_width(false)
        .propagate_natural_height(false)
        .child(&stack)
        .build();
    raiz.append(&nav_scroll);
    raiz.append(&cuerpo);

    let contenedor = GBox::new(Orientation::Vertical, 0);
    let cabecera = GBox::new(Orientation::Horizontal, 6);
    cabecera.add_css_class("gea-titlebar");
    let menu_toggle = Button::with_label("☰");
    menu_toggle.add_css_class("gea-window-control");
    menu_toggle.set_tooltip_text(Some("Mostrar / ocultar navegación"));
    let nav = nav_scroll.clone();
    menu_toggle.connect_clicked(move |_| nav.set_visible(!nav.is_visible()));
    cabecera.append(&menu_toggle);
    let titulo = etiqueta("Gea");
    titulo.set_wrap(false);
    titulo.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    titulo.add_css_class("title-2");
    titulo.set_hexpand(true);
    cabecera.append(&titulo);
    for (css_dot, p, s, tip) in [
        ("gea-accent-vortex", "#A855F7", "#2DD4BF", "Vortex Glass"),
        ("gea-accent-matrix", "#00FF66", "#00D1FF", "Matrix"),
        ("gea-accent-rosepine", "#EB6F92", "#C4A7E7", "Rosé Pine"),
        ("gea-accent-neon", "#FF2A5F", "#FFB020", "Neon Red"),
    ] {
        let dot = Button::new();
        dot.add_css_class("gea-accent-dot");
        dot.add_css_class(css_dot);
        dot.set_valign(gtk4::Align::Center);
        dot.set_tooltip_text(Some(tip));
        let prov = vortex_prov.clone();
        let flag = camaleon_activo.clone();
        dot.connect_clicked(move |_| {
            flag.set(false);
            ui_estilo::aplicar_css_vortex(&prov, &ui_estilo::TemaVortex::con_acentos(p, s));
        });
        cabecera.append(&dot);
    }
    let btn_camaleon = Button::with_label(gea::idioma::tr("vortex.camaleon"));
    btn_camaleon.add_css_class("gea-pill");
    btn_camaleon.set_tooltip_text(Some(gea::idioma::tr("vortex.camaleon_on")));
    {
        let prov = vortex_prov.clone();
        let flag = camaleon_activo.clone();
        btn_camaleon.connect_clicked(move |b| {
            let nuevo = !flag.get();
            flag.set(nuevo);
            if nuevo {
                ui_estilo::aplicar_css_vortex(&prov, &ui_estilo::TemaVortex::camaleon_actual());
                b.set_label(gea::idioma::tr("vortex.clasico"));
                b.add_css_class("gea-cta");
            } else {
                ui_estilo::aplicar_css_vortex(&prov, &ui_estilo::TemaVortex::vortex_defecto());
                b.set_label(gea::idioma::tr("vortex.camaleon"));
                b.remove_css_class("gea-cta");
            }
        });
    }
    cabecera.append(&btn_camaleon);
    let aviso = etiqueta("");
    aviso.add_css_class("dim-label");
    aviso.set_visible(false);
    aviso.set_margin_start(12);
    aviso.set_margin_end(12);
    let minimizar = Button::with_label("−");
    let maximizar = Button::with_label("□");
    let cerrar = Button::with_label("✕");
    for (b, t) in [
        (&minimizar, "Minimizar"),
        (&maximizar, "Maximizar / restaurar"),
        (&cerrar, "Cerrar"),
    ] {
        b.add_css_class("gea-window-control");
        b.set_tooltip_text(Some(t));
        cabecera.append(b);
    }
    cerrar.add_css_class("gea-close");
    contenedor.append(&cabecera);
    raiz.set_vexpand(true);
    contenedor.append(&raiz);
    contenedor.append(&aviso);
    let ventana: ApplicationWindow = ApplicationWindow::builder()
        .application(app)
        .title("Gea")
        .decorated(false)
        .default_width(1160)
        .default_height(740)
        .child(&contenedor)
        .build();
    ventana.add_css_class("gea-vortex");
    // Eventos de tamaño reales de GDK, sin sondeo ni dependencias de Hyprland.
    // En ventanas angostas ocultamos el menú; ☰ permite abrirlo manualmente.
    let nav = nav_scroll.downgrade();
    ventana.connect_realize(move |w| {
        if let Some(surface) = w.surface() {
            let nav = nav.clone();
            let compacto = std::cell::Cell::new(None);
            surface.connect_layout(move |_, ancho, _| {
                let estrecho = ancho < 760;
                if compacto.replace(Some(estrecho)) != Some(estrecho) {
                    if let Some(nav) = nav.upgrade() {
                        nav.set_visible(!estrecho);
                    }
                }
            });
        }
    });
    let icono = maximizar.downgrade();
    let actualizar_max: Rc<dyn Fn(&ApplicationWindow)> = Rc::new(move |w| {
        if let Some(b) = icono.upgrade() {
            // GTK puede notificar maximizado aunque Hyprland simplemente esté en mosaico.
            let maximizada = if gea::ventanas::disponible() {
                gea::ventanas::estado_gea()
                    .map(|v| v.fullscreen != 0)
                    .unwrap_or(false)
            } else {
                w.is_maximized()
            };
            b.set_label(if maximizada { "❐" } else { "□" });
            b.set_tooltip_text(Some(if maximizada { "Restaurar" } else { "Maximizar" }));
        }
    });
    let actual = actualizar_max.clone();
    ventana.connect_maximized_notify(move |w| actual(w));
    let actual = actualizar_max.clone();
    ventana.connect_is_active_notify(move |w| actual(w));
    let actual = actualizar_max.clone();
    let w = ventana.downgrade();
    glib::timeout_add_local_once(std::time::Duration::from_millis(450), move || {
        if let Some(w) = w.upgrade() {
            actual(&w);
        }
    });
    let w = ventana.downgrade();
    let aviso_min = aviso.clone();
    minimizar.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            if gea::ventanas::disponible() {
                if let Err(e) = gea::ventanas::accion_gea(gea::ventanas::Accion::Minimizar) {
                    aviso_min.set_label(&format!("No se pudo minimizar: {e}"));
                    aviso_min.set_visible(true);
                }
            } else {
                w.minimize();
            }
        }
    });
    let w = ventana.downgrade();
    let actual = actualizar_max.clone();
    maximizar.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            if gea::ventanas::disponible() {
                if let Err(e) = gea::ventanas::accion_gea(gea::ventanas::Accion::Maximizar) {
                    aviso.set_label(&format!("No se pudo maximizar: {e}"));
                    aviso.set_visible(true);
                }
                let w = w.downgrade();
                let actual = actual.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                    if let Some(w) = w.upgrade() {
                        actual(&w);
                    }
                });
            } else if w.is_maximized() {
                w.unmaximize()
            } else {
                w.maximize()
            }
        }
    });
    let w = ventana.downgrade();
    cerrar.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            w.close()
        }
    });
    ventana
}

fn dir_config_usuario() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty() && std::path::Path::new(v).is_absolute())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
}

/// Evalúa en segundo plano la alternancia Día/Noche y el modo rendimiento en juegos sin bloquear GTK4.
fn iniciar_temporizador_dia_noche() {
    use std::sync::{Arc, Mutex};
    let ultimo: Arc<Mutex<Option<gea::personalizacion::TurnoVisual>>> = Arc::new(Mutex::new(None));
    let estado_perf: Arc<Mutex<gea::juego::EstadoRendimiento>> =
        Arc::new(Mutex::new(gea::juego::EstadoRendimiento::Reposo));
    glib::timeout_add_local(std::time::Duration::from_secs(60), move || {
        let ultimo_bg = ultimo.clone();
        let perf_bg = estado_perf.clone();
        std::thread::spawn(move || {
            let sys = gea::sistema::cargar();
            let ajustes =
                gea::personalizacion::cargar_ajustes(&gea::personalizacion::dir_personalizacion())
                    .ok();
            let dn_activo = ajustes
                .as_ref()
                .and_then(|a| a.dia_noche.as_ref())
                .is_some_and(|p| p.activo);
            let perf_actual = perf_bg
                .lock()
                .map(|g| *g)
                .unwrap_or(gea::juego::EstadoRendimiento::Reposo);
            let necesita_juego = (dn_activo && sys.pausa_juegos)
                || sys.modo_rendimiento_juegos
                || perf_actual == gea::juego::EstadoRendimiento::Activo;
            let hay_juego = necesita_juego && gea::juego::hay_juego();

            // 1) Modo rendimiento temporal en Hyprland (no toca archivos en disco ni spamea hyprctl).
            let (nuevo_perf, accion) =
                gea::juego::paso_rendimiento(perf_actual, sys.modo_rendimiento_juegos, hay_juego);
            match accion {
                gea::juego::AccionRendimiento::Activar => {
                    if let Err(e) = gea::juego::activar_modo_rendimiento_hyprland() {
                        eprintln!("[gea] Modo rendimiento no activado: {e}");
                    } else if let Ok(mut g) = perf_bg.lock() {
                        *g = nuevo_perf;
                    }
                }
                gea::juego::AccionRendimiento::Restaurar => {
                    if let Err(e) = gea::juego::restaurar_modo_rendimiento_hyprland() {
                        eprintln!("[gea] Modo rendimiento no restaurado: {e}");
                    } else if let Ok(mut g) = perf_bg.lock() {
                        *g = nuevo_perf;
                    }
                }
                gea::juego::AccionRendimiento::Nada => {}
            }

            // 2) Alternancia Día/Noche (pospuesta si hay juego abierto y pausa_juegos está activa).
            let Some(ajustes) = ajustes else {
                return;
            };
            let Some(prog) = ajustes.dia_noche.as_ref().filter(|p| p.activo) else {
                return;
            };
            let Some(hora) = gea::personalizacion::hora_local_actual() else {
                return;
            };
            let prev = ultimo_bg.lock().ok().and_then(|g| *g);
            let Some((turno, estilo, colores)) = gea::personalizacion::evaluar_turno_pendiente(
                prog,
                hora,
                sys.pausa_juegos && hay_juego,
                prev,
            ) else {
                return;
            };
            if let (Some(col), Some(cfg)) = (colores, dir_config_usuario()) {
                let mut nuevo = ajustes.clone();
                nuevo.colores = Some(col);
                if let Err(e) = gea::personalizacion::aplicar_personalizacion(&cfg, &nuevo) {
                    eprintln!("[gea] Día/Noche no aplicado ({estilo}): {e}");
                    return;
                }
            }
            if let Ok(mut g) = ultimo_bg.lock() {
                *g = Some(turno);
            }
        });
        glib::ControlFlow::Continue
    });
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (smoke, preview) = match gea::cli::parsear_args(&args) {
        Ok(gea::cli::AccionCli::Gui { smoke, preview }) => (smoke, preview),
        Ok(otra) => {
            return match gea::cli::ejecutar(otra) {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        Err(e) => {
            eprintln!("{e}");
            return glib::ExitCode::FAILURE;
        }
    };
    let app = Application::builder()
        .flags(if smoke || preview {
            gtk4::gio::ApplicationFlags::NON_UNIQUE
        } else {
            gtk4::gio::ApplicationFlags::empty()
        })
        .application_id("io.pilahito.Gea")
        .build();
    app.connect_activate(move |app| {
        if !smoke {
            if let Some(v) = app.windows().first() {
                if gea::ventanas::disponible() {
                    if let Err(e) = gea::ventanas::restaurar_gea_si_oculta() {
                        eprintln!("{e}");
                    }
                }
                v.present();
                return;
            }
        }
        if gea::idioma::idioma_interfaz().de_derecha_a_izquierda() {
            gtk4::Widget::set_default_direction(gtk4::TextDirection::Rtl);
        }
        let ventana = construir(app);
        if smoke {
            println!("ventana OK");
            app.quit();
        } else {
            iniciar_temporizador_dia_noche();
            ventana.present();
        }
    });
    let salida = app.run_with_args(&["gea"]);
    gea::ia_local::parar_modelo();
    salida
}
