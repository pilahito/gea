//! Gea: interfaz GTK4. Cinco pantallas con datos reales de la biblioteca, el buscador y el
//! catálogo de modelos. `--smoke` construye la ventana sin mostrarla (comprobación rápida).

use gea::biblioteca;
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

fn con_scroll(hijo: &impl IsA<gtk4::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder().child(hijo).vexpand(true).build()
}

fn pagina_biblioteca() -> GBox {
    let p = pagina("Biblioteca de escritorios");
    let lib = biblioteca::cargar(&biblioteca::ruta_datos()).unwrap_or_default();
    let lb = lista();
    if lib.entradas.is_empty() {
        lb.append(&fila("Aún no hay escritorios. Añade uno en Descubrir."));
    }
    for e in &lib.entradas {
        let estado = if e.verificado { "Verificado" } else { "No verificado" };
        let fav = if e.favorito { "★ " } else { "" };
        lb.append(&fila(&format!("{fav}{} · {estado}", e.nombre)));
    }
    p.append(&con_scroll(&lb));
    p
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
    let p = pagina("Opciones avanzadas");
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
    stack.add_titled(&pagina_opciones(), Some("opciones"), "Opciones avanzadas");

    let barra = StackSidebar::new();
    barra.set_stack(&stack);

    let raiz = GBox::new(Orientation::Horizontal, 0);
    raiz.append(&barra);
    raiz.append(&stack);

    ApplicationWindow::builder()
        .application(app)
        .title("Gea")
        .default_width(1000)
        .default_height(640)
        .child(&raiz)
        .build()
}

fn main() -> glib::ExitCode {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let app = Application::builder()
        .application_id("io.pilahito.Gea")
        .build();
    app.connect_activate(move |app| {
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
