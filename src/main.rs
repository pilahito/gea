//! Gea: interfaz GTK4. Cinco pantallas con datos reales de la biblioteca, el buscador y el
//! catálogo de modelos. `--smoke` construye la ventana sin mostrarla (comprobación rápida).

mod ui_apariencia;
mod ui_tienda;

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
    let p = pagina("Rotación de escritorios");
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

fn pagina_opciones() -> GBox {
    let p = pagina("Configuración");
    p.append(&etiqueta(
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
    p.append(&con_scroll(&lb));
    p.append(&fila_suelta("Usar reconocimiento de imágenes", false));
    p
}

/// Analiza una carpeta local o descarga un repositorio sin ejecutar su código.
fn pagina_importar() -> GBox {
    let p = pagina("Importar dotfiles");
    p.append(&etiqueta("Pega un repositorio público de GitHub, GitLab o Codeberg, o indica una carpeta local. Los enlaces a otras comunidades se guardan sin instalar."));
    let ruta = gtk4::Entry::builder()
        .placeholder_text("Enlace HTTPS o /ruta/local")
        .hexpand(true)
        .build();
    let boton = Button::with_label("Analizar");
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
    let p = pagina("Ventanas");
    p.append(&etiqueta("Gestiona las ventanas abiertas y recupera las minimizadas. Adaptador de Hyprland 0.57 (Lua)."));
    let estado = etiqueta("");
    let actualizar = Button::with_label("Actualizar ventanas");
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
                            boton.connect_clicked(move |_| match gea::ventanas::ejecutar(&direccion,accion) {
                            Ok(())=>estado.set_label("Solicitud enviada. Actualiza la lista para comprobar el resultado."),
                            Err(e)=>estado.set_label(&e),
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
    estado.set_label(if gea::ventanas::disponible() {
        "Pulsa Actualizar para ver las ventanas."
    } else {
        "Adaptador no disponible en esta sesión. No se enviará ningún comando."
    });
    p
}

fn construir(app: &Application) -> ApplicationWindow {
    let (_proveedor, apariencia) = ui_apariencia::crear();
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_transition_duration(160);
    stack.add_titled(
        &ui_tienda::biblioteca_ui(),
        Some("biblioteca"),
        "Mi biblioteca",
    );
    stack.add_titled(&ui_tienda::explorar_ui(), Some("descubrir"), "Explorar");
    stack.add_titled(&pagina_importar(), Some("importar"), "Importar dotfiles");
    stack.add_titled(&pagina_ventanas(), Some("ventanas"), "Ventanas");
    stack.add_titled(&pagina_rotacion(), Some("rotacion"), "Rotación");
    stack.add_titled(&pagina_widgets(), Some("widgets"), "Widgets");
    stack.add_titled(&pagina_opciones(), Some("opciones"), "Configuración");

    stack.add_titled(&apariencia, Some("apariencia"), "Apariencia");
    if std::env::args().any(|a| a == "--explorar") {stack.set_visible_child_name("descubrir");}
    if std::env::args().any(|a| a == "--apariencia") {stack.set_visible_child_name("apariencia");}
    let barra = GBox::new(Orientation::Vertical, 0);
    barra.add_css_class("gea-navigation");
    barra.set_width_request(196);
    let marca = etiqueta("GEA");
    marca.add_css_class("gea-brand");
    barra.append(&marca);
    let menu = StackSidebar::new();
    menu.set_stack(&stack);
    menu.set_vexpand(true);
    barra.append(&menu);
    let sistema = etiqueta("Linux · escritorio personal");
    sistema.add_css_class("gea-sidebar-foot");
    barra.append(&sistema);

    let raiz = GBox::new(Orientation::Horizontal, 0);
    raiz.append(&barra);
    raiz.append(&stack);

    let contenedor = GBox::new(Orientation::Vertical, 0);
    let cabecera = GBox::new(Orientation::Horizontal, 6);
    cabecera.add_css_class("gea-titlebar");
    let titulo = etiqueta("Gea");
    titulo.add_css_class("title-2");
    titulo.set_hexpand(true);
    cabecera.append(&titulo);
    let aviso = etiqueta("");
    aviso.add_css_class("dim-label");
    cabecera.append(&aviso);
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
    let ventana: ApplicationWindow = ApplicationWindow::builder()
        .application(app)
        .title("Gea")
        .decorated(false)
        .default_width(1160)
        .default_height(740)
        .child(&contenedor)
        .build();
    let icono=maximizar.downgrade();
    ventana.connect_maximized_notify(move|w|{if let Some(b)=icono.upgrade(){
        b.set_label(if w.is_maximized(){"❐"}else{"□"});
        b.set_tooltip_text(Some(if w.is_maximized(){"Restaurar"}else{"Maximizar"}));
    }});
    let w = ventana.downgrade();
    minimizar.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            if gea::ventanas::disponible() {
                if let Err(e) = gea::ventanas::accion_gea(gea::ventanas::Accion::Minimizar) {
                    aviso.set_label(&format!("No se pudo minimizar: {e}"));
                }
            } else {
                w.minimize();
            }
        }
    });
    let w = ventana.downgrade();
    maximizar.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            if gea::ventanas::disponible() {
                if let Err(e) = gea::ventanas::accion_gea(gea::ventanas::Accion::Maximizar) {
                    eprintln!("{e}");
                }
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

fn main() -> glib::ExitCode {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let preview = std::env::args().any(|a| a == "--preview");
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
        let ventana = construir(app);
        if smoke {
            println!("ventana OK");
            app.quit();
        } else {
            ventana.present();
        }
    });
    app.run_with_args(&["gea"])
}
