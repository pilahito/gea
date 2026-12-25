//! Apariencia persistente. Gea puede seguir los colores que Vitreus ya publica, sin otro dock.
use gea::idioma::tr;
use gea::paleta::{self, Paleta, Rgb};
use gtk4::{
    glib, prelude::*, Box as GBox, Button, CssProvider, DropDown, Entry, Label, Orientation,
};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct Ajustes {
    #[serde(default)]
    tema: usize,
    #[serde(default)]
    personalizada: Option<Paleta>,
}
fn nombres_tema() -> [&'static str; 8] {
    [
        tr("apr.tema_0"),
        tr("apr.tema_1"),
        tr("apr.tema_2"),
        tr("apr.tema_3"),
        tr("apr.tema_4"),
        tr("apr.tema_5"),
        tr("apr.tema_6"),
        tr("apr.tema_7"),
    ]
}
fn ruta() -> PathBuf {
    gea::rutas::ruta_apariencia()
}
fn ruta_legado() -> PathBuf {
    gea::rutas::ruta_apariencia_legado()
}
fn cargar() -> Ajustes {
    gea::rutas::leer_con_fallback(&ruta(), &ruta_legado())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn oscuro() -> bool {
    gtk4::Settings::default().is_some_and(|s| {
        s.is_gtk_application_prefer_dark_theme()
            || s.gtk_theme_name()
                .is_some_and(|t| t.to_lowercase().contains("dark"))
    })
}
fn dinamica(a: &Ajustes) -> Option<Paleta> {
    match a.tema {
        0 | 6 => paleta::leer_vitreus().ok(),
        7 => a.personalizada.clone(),
        _ => None,
    }
}
fn css_estatica(t: usize) -> &'static str {
    match t {
        2 => include_str!("../estilos/claro.css"),
        3 => include_str!("../estilos/azul-noche.css"),
        4 => include_str!("../estilos/verde-bosque.css"),
        5 => include_str!("../estilos/alto-contraste.css"),
        _ => include_str!("../estilos/grafito.css"),
    }
}
fn aplicar(p: &CssProvider, a: &Ajustes, actual: &RefCell<Option<Paleta>>) {
    let d = dinamica(a);
    let definiciones = if let Some(c) = &d {
        c.css()
    } else {
        css_estatica(if a.tema == 0 {
            if oscuro() {
                1
            } else {
                2
            }
        } else {
            a.tema
        })
        .lines()
        .filter(|l| l.starts_with("@define-color"))
        .collect::<Vec<_>>()
        .join("\n")
    };
    p.load_from_data(&format!("{}\n{}", include_str!("estilo.css"), definiciones));
    *actual.borrow_mut() = d;
}
fn guardar(a: &Ajustes, estado: &Label) {
    if let Err(e) = gea::biblioteca::guardar_json(&ruta(), a) {
        estado.set_label(&format!("No se pudo guardar: {e}"));
    }
}
fn etiqueta(s: &str) -> Label {
    Label::builder().label(s).xalign(0.).wrap(true).build()
}
fn elegir_archivo(b: &Button, campo: &Entry) {
    let chooser = gtk4::FileChooserNative::builder()
        .title(tr("apr.chooser_titulo"))
        .action(gtk4::FileChooserAction::Open)
        .accept_label(tr("apr.elegir"))
        .cancel_label(tr("apr.cancelar"))
        .build();
    if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
        chooser.set_transient_for(Some(&w));
    }
    let campo = campo.clone();
    chooser.connect_response(move |c, r| {
        if r == gtk4::ResponseType::Accept {
            if let Some(p) = c.file().and_then(|f| f.path()) {
                campo.set_text(&p.to_string_lossy());
            }
        }
        c.destroy();
    });
    chooser.show();
}
pub fn crear() -> (CssProvider, GBox, Rc<dyn Fn(PathBuf)>) {
    let proveedor = CssProvider::new();
    let prefs = Rc::new(RefCell::new(cargar()));
    let nombres = nombres_tema();
    if prefs.borrow().tema >= nombres.len() {
        prefs.borrow_mut().tema = 0;
    }
    let actual = Rc::new(RefCell::new(None));
    aplicar(&proveedor, &prefs.borrow(), &actual);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &proveedor,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let p = GBox::new(Orientation::Vertical, 16);
    p.set_margin_top(24);
    p.set_margin_start(24);
    p.set_margin_end(24);
    let h = etiqueta(tr("apr.titulo"));
    h.add_css_class("gea-page-title");
    p.append(&h);
    p.append(&etiqueta(tr("apr.subtitulo")));
    let tarjeta = GBox::new(Orientation::Vertical, 10);
    tarjeta.add_css_class("gea-card");
    let l = etiqueta(tr("apr.paleta_titulo"));
    l.add_css_class("gea-card-title");
    tarjeta.append(&l);
    let lista = DropDown::from_strings(&nombres);
    lista.set_selected(prefs.borrow().tema as u32);
    tarjeta.append(&lista);
    let estado = etiqueta("");
    estado.add_css_class("dim-label");
    tarjeta.append(&estado);
    let resumen = etiqueta("");
    resumen.add_css_class("dim-label");
    tarjeta.append(&resumen);
    let mostrar: Rc<dyn Fn()> = Rc::new({
        let a = actual.clone();
        let prefs = prefs.clone();
        let l = resumen.clone();
        move || {
            if let Some(p) = &*a.borrow() {
                l.set_label(&format!(
                    "Fondo {} · panel/dock {} · acento {}",
                    p.tint.hex(),
                    p.panel.hex(),
                    p.mint.hex()
                ));
            } else if prefs.borrow().tema == 6 {
                l.set_label(tr("apr.no_vitreus"));
            } else {
                l.set_label(tr("apr.local"));
            }
        }
    });
    mostrar();
    p.append(&tarjeta);
    let import = GBox::new(Orientation::Vertical, 10);
    import.add_css_class("gea-card");
    let t = etiqueta(tr("apr.generar_titulo"));
    t.add_css_class("gea-card-title");
    import.append(&t);
    let fila = GBox::new(Orientation::Horizontal, 6);
    let campo = Entry::builder()
        .placeholder_text(tr("apr.generar_hint"))
        .hexpand(true)
        .width_chars(12)
        .build();
    let elegir = Button::with_label(tr("apr.elegir_archivo"));
    let generar = Button::with_label(tr("apr.generar"));
    generar.add_css_class("suggested-action");
    import.append(&campo);
    fila.append(&elegir);
    fila.append(&generar);
    import.append(&fila);
    import.append(&etiqueta(tr("apr.generar_nota")));
    p.append(&import);
    let c = campo.clone();
    elegir.connect_clicked(move |b| elegir_archivo(b, &c));
    let a = prefs.clone();
    let pr = proveedor.clone();
    let ac = actual.clone();
    let st = estado.clone();
    let ms = mostrar.clone();
    lista.connect_selected_notify(move |l| {
        a.borrow_mut().tema = l.selected() as usize;
        aplicar(&pr, &a.borrow(), &ac);
        ms();
        st.set_label(tr("apr.guardada"));
        guardar(&a.borrow(), &st);
    });
    let a = prefs.clone();
    let ac = actual.clone();
    let pr = proveedor.clone();
    let st = estado.clone();
    let campo_paleta = campo.clone();
    let generar_paleta = generar.clone();
    let list = lista.clone();
    let ms = mostrar.clone();
    generar.connect_clicked(move |b| {
        let input = campo.text().trim().to_owned();
        if input.is_empty() {
            st.set_label(tr("apr.elige_entrada"));
            return;
        }
        let claro = !oscuro();
        b.set_sensitive(false);
        st.set_label(tr("apr.generando"));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = if let Some(c) = Rgb::leer(&input) {
                Ok(Paleta::desde_color(c, claro))
            } else {
                let p = std::path::Path::new(&input);
                if p.extension().is_some_and(|e| e == "plm") {
                    std::fs::metadata(p)
                        .map_err(|e| e.to_string())
                        .and_then(|m| {
                            if m.len() <= 32 * 1024 {
                                std::fs::read_to_string(p).map_err(|e| e.to_string())
                            } else {
                                Err("Paleta demasiado grande".into())
                            }
                        })
                        .and_then(|s| Paleta::desde_vitreus(&s))
                } else {
                    Paleta::desde_imagen(p)
                }
            };
            let _ = tx.send(r);
        });
        let (b, a, pr, ac, st, list, ms) = (
            b.clone(),
            a.clone(),
            pr.clone(),
            ac.clone(),
            st.clone(),
            list.clone(),
            ms.clone(),
        );
        glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            match rx.try_recv() {
                Ok(Ok(p)) => {
                    let mut prefs = a.borrow_mut();
                    prefs.personalizada = Some(p);
                    prefs.tema = 7;
                    drop(prefs);
                    list.set_selected(7);
                    aplicar(&pr, &a.borrow(), &ac);
                    ms();
                    st.set_label(tr("apr.paleta_guardada"));
                    guardar(&a.borrow(), &st);
                    b.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    st.set_label(&e);
                    b.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    b.set_sensitive(true);
                    st.set_label(tr("apr.paleta_error"));
                    glib::ControlFlow::Break
                }
                Err(_) => glib::ControlFlow::Continue,
            }
        });
    });
    let dock = GBox::new(Orientation::Vertical, 10);
    dock.add_css_class("gea-card");
    let t = etiqueta(tr("apr.dock_titulo"));
    t.add_css_class("gea-card-title");
    dock.append(&t);
    dock.append(&etiqueta(tr("apr.dock_desc")));
    let exportar = Button::with_label(tr("apr.exportar"));
    dock.append(&exportar);
    let a = actual.clone();
    let st = estado.clone();
    exportar.connect_clicked(move |b| {
        let Some(pal) = a.borrow().clone() else {
            st.set_label(tr("apr.exportar_aviso"));
            return;
        };
        let Some(home) = std::env::var_os("HOME") else {
            st.set_label("HOME not set");
            return;
        };
        let dir = PathBuf::from(home).join(".config/pleamar/vitreus-palettes");
        let d = gtk4::MessageDialog::builder()
            .modal(true)
            .text(tr("apr.exportar_q"))
            .secondary_text(format!("TOML -> {}", dir.display()))
            .buttons(gtk4::ButtonsType::YesNo)
            .build();
        if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
            d.set_transient_for(Some(&w));
        }
        let st = st.clone();
        d.connect_response(move |d, r| {
            d.close();
            if r == gtk4::ResponseType::Yes {
                st.set_label(&match paleta::exportar(&pal, &dir) {
                    Ok(p) => format!("Exportada: {}. Selecciónala en Vitreus.", p.display()),
                    Err(e) => e,
                });
            }
        });
        d.present();
    });
    p.append(&dock);

    // Releer únicamente los 11 literales de la paleta cada dos segundos; no hacer IPC.
    // Se aplica CSS solo al cambiar el color, y no cuando esta ventana ya no existe.
    let a = prefs.clone();
    let pr = proveedor.clone();
    let ac = actual.clone();
    let ms = mostrar.clone();
    let debil = p.downgrade();
    glib::timeout_add_local(std::time::Duration::from_secs(2), move || {
        if debil.upgrade().is_none() {
            return glib::ControlFlow::Break;
        }
        if matches!(a.borrow().tema, 0 | 6) && dinamica(&a.borrow()) != *ac.borrow() {
            aplicar(&pr, &a.borrow(), &ac);
            ms();
        }
        glib::ControlFlow::Continue
    });
    if let Some(s) = gtk4::Settings::default() {
        let a = prefs.clone();
        let pr = proveedor.clone();
        let ac = actual.clone();
        let ms = mostrar.clone();
        s.connect_gtk_theme_name_notify(move |_| {
            if a.borrow().tema == 0 {
                aplicar(&pr, &a.borrow(), &ac);
                ms();
            }
        });
        let a = prefs.clone();
        let pr = proveedor.clone();
        let ac = actual.clone();
        let ms = mostrar.clone();
        s.connect_gtk_application_prefer_dark_theme_notify(move |_| {
            if a.borrow().tema == 0 {
                aplicar(&pr, &a.borrow(), &ac);
                ms();
            }
        });
    }
    let aplicar_imagen: Rc<dyn Fn(PathBuf)> = Rc::new(move |ruta_img: PathBuf| {
        campo_paleta.set_text(&ruta_img.to_string_lossy());
        generar_paleta.emit_clicked();
    });
    (proveedor, p, aplicar_imagen)
}
