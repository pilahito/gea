//! Gea: interfaz GTK4. Cinco pantallas con datos reales de la biblioteca, el buscador y el
//! catálogo de modelos. `--smoke` construye la ventana sin mostrarla (comprobación rápida).

use gea::biblioteca;
use gea::decoracion;
use gea::busqueda::Busqueda;
use gea::buscar::Tipo;
use gea::descubrir;
use gea::modelos;
use gtk4::prelude::*;
use gtk4::{
    glib, Application, ApplicationWindow, Box as GBox, Button, DropDown, Label, ListBox,
    ListBoxRow, Orientation, ScrolledWindow, SelectionMode, Stack, StackSidebar, Switch,
};
use std::cell::RefCell;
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

/// Fila con interruptor que avisa del cambio (para guardar el ajuste).
fn fila_ajuste(texto: &str, activo: bool, al_cambiar: impl Fn(bool) + 'static) -> ListBoxRow {
    let r = fila_con_interruptor(texto, activo);
    if let Some(sw) = r
        .child()
        .and_then(|c| c.last_child())
        .and_then(|w| w.downcast::<Switch>().ok())
    {
        sw.connect_state_set(move |_, estado| {
            al_cambiar(estado);
            gtk4::glib::Propagation::Proceed
        });
    }
    r
}

fn con_scroll(hijo: &impl IsA<gtk4::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder().child(hijo).vexpand(true).build()
}

fn pagina_biblioteca() -> GBox {
    let p = pagina("Biblioteca de escritorios");
    let lb = lista();
    llenar_biblioteca(&lb);
    p.append(&con_scroll(&lb));
    p
}

/// Vuelve a dibujar la lista leyendo el disco: favoritos primero, con botón ★/☆ en cada fila.
fn llenar_biblioteca(lb: &ListBox) {
    while let Some(hijo) = lb.first_child() {
        lb.remove(&hijo);
    }
    let lib = biblioteca::cargar(&biblioteca::ruta_datos()).unwrap_or_default();
    if lib.entradas.is_empty() {
        lb.append(&fila("Aún no hay escritorios. Añade uno en Descubrir."));
        return;
    }
    for e in lib.ordenadas() {
        let estado = if e.verificado { "Verificado" } else { "No verificado" };
        let r = ListBoxRow::new();
        let caja = GBox::new(Orientation::Horizontal, 12);
        caja.set_margin_top(6);
        caja.set_margin_bottom(6);
        caja.set_margin_start(12);
        caja.set_margin_end(12);
        let texto = etiqueta(&format!("{} · {estado}", e.nombre));
        texto.set_hexpand(true);
        let boton = Button::with_label(if e.favorito { "★" } else { "☆" });
        boton.set_tooltip_text(Some(if e.favorito {
            "Quitar de favoritos"
        } else {
            "Añadir a favoritos"
        }));
        let id = e.id.clone();
        let lb_c = lb.clone();
        boton.connect_clicked(move |_| {
            let ruta = biblioteca::ruta_datos();
            if let Ok(mut b) = biblioteca::cargar(&ruta) {
                if b.alternar_favorito(&id).is_some() {
                    let _ = biblioteca::guardar(&ruta, &b);
                }
            }
            llenar_biblioteca(&lb_c);
        });
        caja.append(&texto);
        caja.append(&boton);
        r.set_child(Some(&caja));
        lb.append(&r);
    }
}

fn pagina_descubrir() -> GBox {
    let p = pagina("Descubrir");
    let fila_control = GBox::new(Orientation::Horizontal, 8);
    let tipo = DropDown::from_strings(&["Dotfiles", "Widgets", "Fondos"]);
    let recargar = Button::with_label("Recargar");
    fila_control.append(&tipo);
    fila_control.append(&recargar);
    p.append(&fila_control);

    let estado = etiqueta("Pulsa Recargar para buscar en GitHub.");
    let resultados = lista();
    p.append(&estado);
    p.append(&con_scroll(&resultados));

    // Búsqueda activa: se conserva entre pulsaciones para traer la página siguiente.
    let activa: Rc<RefCell<Option<(Tipo, Busqueda)>>> = Rc::new(RefCell::new(None));

    recargar.connect_clicked(move |_| {
        let tipo_elegido = match tipo.selected() {
            1 => Tipo::Widgets,
            2 => Tipo::Fondos,
            _ => Tipo::Dotfiles,
        };
        let mut activa_ref = activa.borrow_mut();
        let reiniciar = activa_ref.as_ref().map(|(t, _)| *t != tipo_elegido).unwrap_or(true);
        if reiniciar {
            match Busqueda::nuevo(tipo_elegido, None, None, None) {
                Ok(b) => *activa_ref = Some((tipo_elegido, b)),
                Err(e) => {
                    estado.set_label(&format!("No se pudo preparar la búsqueda: {e}"));
                    return;
                }
            }
        }
        let lib = biblioteca::cargar(&biblioteca::ruta_datos()).unwrap_or_default();
        let (_, busqueda) = activa_ref.as_mut().expect("búsqueda preparada arriba");
        // Petición de red en el hilo principal: MVP. Pasará a un hilo aparte más adelante.
        match busqueda.recargar(&lib, descubrir::buscar_con_curl) {
            Ok(nuevos) if nuevos.is_empty() => {
                estado.set_label("No hay más resultados nuevos para esta búsqueda.")
            }
            Ok(nuevos) => {
                estado.set_label(&format!("{} resultados nuevos.", nuevos.len()));
                for c in nuevos {
                    let lic = c.licencia.clone().unwrap_or_else(|| "sin licencia".into());
                    resultados.append(&fila(&format!(
                        "{} · ★{} · {} · {}",
                        c.nombre_completo, c.estrellas, lic, c.descripcion
                    )));
                }
            }
            Err(e) => estado.set_label(&format!("Error al buscar: {e}")),
        }
    });
    p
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
    lb.append(&fila_con_interruptor("Preguntar a Gemini (pendiente: falta la clave)", false));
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

    // Decoración: solo se crea si el dotfiles no la trae; aquí se puede desactivar.
    p.append(&etiqueta(
        "Si un dotfiles no trae botones de ventana ni dock, Gea los crea con sus colores. \
         Si ya los trae, no se integra nada.",
    ));
    let lb_deco = lista();
    let ruta = decoracion::ruta_ajustes();
    let a = decoracion::cargar_ajustes(&ruta);
    let r1 = ruta.clone();
    lb_deco.append(&fila_ajuste("Botones − □ ✕ con los colores del dotfiles", a.botones, move |v| {
        let mut a = decoracion::cargar_ajustes(&r1);
        a.botones = v;
        let _ = decoracion::guardar_ajustes(&r1, &a);
    }));
    let r2 = ruta;
    lb_deco.append(&fila_ajuste("Dock con los colores del dotfiles", a.dock, move |v| {
        let mut a = decoracion::cargar_ajustes(&r2);
        a.dock = v;
        let _ = decoracion::guardar_ajustes(&r2, &a);
    }));
    p.append(&lb_deco);
    p
}

/// Aplica la hoja de estilos de Gea (src/estilo.css) a toda la pantalla.
fn aplicar_estilo() {
    let proveedor = gtk4::CssProvider::new();
    proveedor.load_from_data(include_str!("estilo.css"));
    if let Some(pantalla) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &pantalla,
            &proveedor,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn construir(app: &Application) -> ApplicationWindow {
    aplicar_estilo();
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.add_titled(&pagina_biblioteca(), Some("biblioteca"), "Biblioteca");
    stack.add_titled(&pagina_descubrir(), Some("descubrir"), "Descubrir");
    stack.add_titled(&pagina_rotacion(), Some("rotacion"), "Rotación");
    stack.add_titled(&pagina_widgets(), Some("widgets"), "Widgets");
    stack.add_titled(&pagina_opciones(), Some("opciones"), "Configuración");

    let barra = StackSidebar::new();
    barra.set_stack(&stack);

    let raiz = GBox::new(Orientation::Horizontal, 0);
    raiz.append(&barra);
    raiz.append(&stack);

    let ventana = ApplicationWindow::builder()
        .application(app)
        .title("Gea")
        .default_width(1000)
        .default_height(640)
        .build();
    // Sin barra del sistema: Gea dibuja la suya, con sus propios botones.
    ventana.set_decorated(false);
    let contenido = GBox::new(Orientation::Vertical, 0);
    contenido.append(&barra_titulo(&ventana));
    contenido.append(&raiz);
    ventana.set_child(Some(&contenido));
    ventana
}

/// Barra de título de Gea: nombre y los tres botones (minimizar, maximizar, cerrar).
fn barra_titulo(ventana: &ApplicationWindow) -> GBox {
    let barra = GBox::new(Orientation::Horizontal, 6);
    barra.add_css_class("gea-barra");
    let titulo = Label::new(Some("Gea"));
    titulo.add_css_class("gea-barra-titulo");
    titulo.set_hexpand(true);
    titulo.set_xalign(0.0);

    let minimizar = Button::with_label("−");
    minimizar.add_css_class("gea-control");
    minimizar.set_tooltip_text(Some("Minimizar"));
    let maximizar = Button::with_label("□");
    maximizar.add_css_class("gea-control");
    maximizar.set_tooltip_text(Some("Maximizar"));
    let cerrar = Button::with_label("✕");
    cerrar.add_css_class("gea-control");
    cerrar.add_css_class("gea-cerrar");
    cerrar.set_tooltip_text(Some("Cerrar"));

    let v = ventana.clone();
    minimizar.connect_clicked(move |_| v.minimize());
    let v = ventana.clone();
    maximizar.connect_clicked(move |_| {
        if v.is_maximized() {
            v.unmaximize();
        } else {
            v.maximize();
        }
    });
    let v = ventana.clone();
    cerrar.connect_clicked(move |_| v.close());

    barra.append(&titulo);
    barra.append(&minimizar);
    barra.append(&maximizar);
    barra.append(&cerrar);
    barra
}

fn main() -> glib::ExitCode {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let app = Application::builder()
        .application_id("io.pilahito.Gea")
        .build();
    app.connect_activate(move |app| {
        // Si Gea ya está abierta (aunque esté minimizada), se muestra la misma ventana.
        if !smoke {
            if let Some(existente) = app.windows().first() {
                existente.present();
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
