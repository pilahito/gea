//! Personalizar → Cursores: elegir, probar en vivo, volver atrás y descargar más.

use gea::cursores::{self, Cursor, Dibujo, Paquete};
use gea::idioma::{dos, tr};
use gtk4::{
    gdk, glib, prelude::*, Box as GBox, Button, DropDown, FlowBox, Label, Orientation, Picture,
    SearchEntry,
};
use std::cell::RefCell;
use std::rc::Rc;

const MAX_TARJETAS: usize = 60;

type Lista = Rc<RefCell<Vec<(Cursor, Option<gdk::MemoryTexture>)>>>;

fn texto(s: &str) -> Label {
    Label::builder().label(s).xalign(0.0).wrap(true).build()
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
    glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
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

fn textura(d: Dibujo) -> gdk::MemoryTexture {
    gdk::MemoryTexture::new(
        d.ancho as i32,
        d.alto as i32,
        gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &glib::Bytes::from_owned(d.pixeles),
        d.ancho as usize * 4,
    )
}

pub fn panel() -> GBox {
    let raiz = GBox::new(Orientation::Vertical, 12);
    raiz.set_margin_start(24);
    raiz.set_margin_end(24);
    raiz.set_margin_bottom(24);
    let t = texto(dos("Cursores", "Cursors"));
    t.add_css_class("gea-page-title");
    raiz.append(&t);
    let estado = texto("");
    estado.add_css_class("dim-label");
    raiz.append(&estado);

    let fila = GBox::new(Orientation::Horizontal, 8);
    let buscar = SearchEntry::new();
    buscar.set_hexpand(true);
    buscar.set_placeholder_text(Some(dos("Buscar cursor", "Search cursor")));
    let volver = Button::with_label(dos("Volver al anterior", "Back to previous"));
    fila.append(&buscar);
    fila.append(&volver);
    raiz.append(&fila);

    let grilla = FlowBox::new();
    grilla.set_selection_mode(gtk4::SelectionMode::None);
    grilla.set_homogeneous(true);
    grilla.set_min_children_per_line(2);
    grilla.set_max_children_per_line(6);
    grilla.set_column_spacing(10);
    grilla.set_row_spacing(10);
    raiz.append(&grilla);

    let lista: Lista = Rc::new(RefCell::new(Vec::new()));
    let pintar: Rc<dyn Fn()> = Rc::new({
        let (grilla, lista, estado, buscar, volver) = (
            grilla.clone(),
            lista.clone(),
            estado.clone(),
            buscar.clone(),
            volver.clone(),
        );
        move || {
            while let Some(h) = grilla.first_child() {
                grilla.remove(&h);
            }
            volver.set_sensitive(cursores::hay_previo());
            let en_uso = cursores::actual().0;
            let q = buscar.text().to_lowercase();
            let l = lista.borrow();
            let v: Vec<_> = l
                .iter()
                .filter(|(c, _)| q.is_empty() || c.nombre.to_lowercase().contains(&q))
                .collect();
            estado.set_label(&format!(
                "{} {en_uso} · {} {}{}",
                dos("En uso:", "In use:"),
                v.len(),
                dos("disponibles", "available"),
                if v.len() > MAX_TARJETAS {
                    dos(
                        " · usa el buscador para ver el resto",
                        " · search to see the rest",
                    )
                } else {
                    ""
                }
            ));
            for (c, dibujo) in v.into_iter().take(MAX_TARJETAS) {
                grilla.insert(&tarjeta(c, dibujo.as_ref(), &en_uso, &estado, &grilla), -1);
            }
        }
    });
    let cargar: Rc<dyn Fn()> = Rc::new({
        let (lista, pintar, estado) = (lista.clone(), pintar.clone(), estado.clone());
        move || {
            estado.set_label(dos("Buscando cursores…", "Looking for cursors…"));
            let (lista, pintar) = (lista.clone(), pintar.clone());
            fondo(
                || {
                    cursores::disponibles()
                        .into_iter()
                        .map(|c| {
                            let d = cursores::dibujo(&c);
                            (c, d)
                        })
                        .collect::<Vec<_>>()
                },
                move |v| {
                    *lista.borrow_mut() = v.into_iter().map(|(c, d)| (c, d.map(textura))).collect();
                    pintar();
                },
            );
        }
    });
    {
        let p = pintar.clone();
        buscar.connect_search_changed(move |_| p());
    }
    {
        let (p, e) = (pintar.clone(), estado.clone());
        volver.connect_clicked(move |_| match cursores::volver() {
            Ok(_) => p(),
            Err(x) => e.set_label(&x),
        });
    }
    raiz.append(&panel_descargas(&cargar));
    // Se busca al abrir la pestaña, no al arrancar Gea.
    let c = cargar.clone();
    raiz.connect_map(move |_| c());
    raiz
}

fn tarjeta(
    c: &Cursor,
    dibujo: Option<&gdk::MemoryTexture>,
    en_uso: &str,
    estado: &Label,
    grilla: &FlowBox,
) -> GBox {
    let t = GBox::new(Orientation::Vertical, 6);
    t.add_css_class("gea-card");
    let p = Picture::new();
    p.set_paintable(dibujo);
    p.set_can_shrink(true);
    p.set_size_request(48, 48);
    p.set_halign(gtk4::Align::Center);
    t.append(&p);
    let n = Label::builder()
        .label(&c.nombre)
        .ellipsize(gtk4::pango::EllipsizeMode::Middle)
        .max_width_chars(18)
        .tooltip_text(&c.nombre)
        .build();
    t.append(&n);
    let usado = c.nombre == en_uso;
    let b = Button::with_label(if usado {
        dos("En uso", "In use")
    } else {
        dos("Usar", "Use")
    });
    b.set_sensitive(!usado);
    if !usado {
        b.add_css_class("suggested-action");
    }
    let (c, estado, grilla) = (c.clone(), estado.clone(), grilla.downgrade());
    b.connect_clicked(move |b| {
        b.set_sensitive(false);
        let (estado, grilla, b, nombre) =
            (estado.clone(), grilla.clone(), b.clone(), c.nombre.clone());
        let c = c.clone();
        fondo(
            move || cursores::usar(&c),
            move |r| match r {
                Ok(()) => {
                    estado.set_label(&format!(
                        "{} {nombre}. {}",
                        dos("En uso:", "In use:"),
                        dos(
                            "Las apps abiertas pueden tardar en cambiarlo hasta que las reinicies.",
                            "Apps already open may keep the old one until restarted."
                        )
                    ));
                    marcar(&grilla, &b);
                }
                Err(e) => {
                    estado.set_label(&e);
                    b.set_sensitive(true);
                }
            },
        );
    });
    t.append(&b);
    t
}

/// Deja `elegido` como el único marcado sin volver a crear las tarjetas.
fn marcar(grilla: &glib::WeakRef<FlowBox>, elegido: &Button) {
    let Some(g) = grilla.upgrade() else { return };
    let mut i = 0;
    while let Some(h) = g.child_at_index(i) {
        i += 1;
        let Some(b) = h
            .child()
            .and_then(|t| t.last_child())
            .and_downcast::<Button>()
        else {
            continue;
        };
        let usado = b == *elegido;
        b.set_sensitive(!usado);
        b.set_label(if usado {
            dos("En uso", "In use")
        } else {
            dos("Usar", "Use")
        });
        if usado {
            b.remove_css_class("suggested-action");
        } else {
            b.add_css_class("suggested-action");
        }
    }
    // La barra de arriba: ya hay algo a lo que volver.
    if let Some(v) = g
        .prev_sibling()
        .and_then(|f| f.last_child())
        .and_downcast::<Button>()
    {
        v.set_sensitive(cursores::hay_previo());
    }
}

/// Paquetes que publican los autores en GitHub.
fn panel_descargas(recargar: &Rc<dyn Fn()>) -> GBox {
    let c = GBox::new(Orientation::Vertical, 8);
    c.add_css_class("gea-card");
    let t = texto(dos("Descargar más", "Get more"));
    t.add_css_class("gea-card-title");
    c.append(&t);
    let fila = GBox::new(Orientation::Horizontal, 8);
    let proyecto = DropDown::from_strings(cursores::PROYECTOS);
    let ver = Button::with_label(dos("Ver paquetes", "Show packages"));
    let paquete = DropDown::from_strings(&[]);
    paquete.set_hexpand(true);
    paquete.set_sensitive(false);
    let bajar = Button::with_label(tr("cat.descargar"));
    bajar.add_css_class("suggested-action");
    bajar.set_sensitive(false);
    fila.append(&proyecto);
    fila.append(&ver);
    fila.append(&paquete);
    fila.append(&bajar);
    c.append(&fila);
    let estado = texto("");
    estado.add_css_class("dim-label");
    c.append(&estado);
    let lista: Rc<RefCell<Vec<Paquete>>> = Rc::new(RefCell::new(Vec::new()));
    {
        let (proyecto, paquete, bajar, estado, lista) = (
            proyecto.clone(),
            paquete.clone(),
            bajar.clone(),
            estado.clone(),
            lista.clone(),
        );
        ver.connect_clicked(move |b| {
            let Some(p) = cursores::PROYECTOS.get(proyecto.selected() as usize) else {
                return;
            };
            b.set_sensitive(false);
            estado.set_label(dos("Consultando GitHub…", "Asking GitHub…"));
            let (b, paquete, bajar, estado, lista) = (
                b.clone(),
                paquete.clone(),
                bajar.clone(),
                estado.clone(),
                lista.clone(),
            );
            fondo(
                move || cursores::paquetes(p),
                move |r| {
                    b.set_sensitive(true);
                    let v = match r {
                        Ok(v) => {
                            estado.set_label("");
                            v
                        }
                        Err(e) => {
                            estado.set_label(&e);
                            Vec::new()
                        }
                    };
                    let nombres: Vec<String> = v
                        .iter()
                        .map(|p| format!("{} · {:.1} MB", p.nombre, p.bytes as f64 / 1e6))
                        .collect();
                    let refs: Vec<&str> = nombres.iter().map(String::as_str).collect();
                    paquete.set_model(Some(&gtk4::StringList::new(&refs)));
                    paquete.set_sensitive(!v.is_empty());
                    bajar.set_sensitive(!v.is_empty());
                    *lista.borrow_mut() = v;
                },
            );
        });
    }
    let recargar = recargar.clone();
    bajar.connect_clicked(move |b| {
        let Some(p) = lista.borrow().get(paquete.selected() as usize).cloned() else {
            return;
        };
        b.set_sensitive(false);
        estado.set_label(dos("Descargando…", "Downloading…"));
        let (b, estado, recargar) = (b.clone(), estado.clone(), recargar.clone());
        fondo(
            move || cursores::descargar(&p),
            move |r| {
                b.set_sensitive(true);
                match r {
                    Ok(v) => {
                        estado.set_label(&format!(
                            "{} {}",
                            dos(
                                "Instalado. Ya puedes usarlo arriba:",
                                "Installed. You can use it above:"
                            ),
                            v.join(", ")
                        ));
                        recargar();
                    }
                    Err(e) => estado.set_label(&e),
                }
            },
        );
    });
    c
}
