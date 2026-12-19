//! Apariencia persistente, sin modificar los temas del sistema.
use gtk4::{prelude::*, Box as GBox, CssProvider, DropDown, Label, Orientation};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, rc::Rc};
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct Ajustes {
    #[serde(default)]
    tema: usize,
}
const NOMBRES: &[&str] = &[
    "Seguir claro/oscuro de GTK",
    "Grafito",
    "Claro",
    "Azul noche",
    "Verde bosque",
    "Alto contraste",
];
fn ruta() -> std::path::PathBuf {
    gea::biblioteca::ruta_datos().with_file_name("apariencia.json")
}
fn cargar() -> Ajustes {
    std::fs::read(ruta())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn tema_real(t: usize) -> usize {
    if t > 0 {
        return t;
    }
    if gtk4::Settings::default().is_some_and(|s| {
        s.is_gtk_application_prefer_dark_theme()
            || s.gtk_theme_name()
                .is_some_and(|t| t.to_lowercase().contains("dark"))
    }) {
        1
    } else {
        2
    }
}
fn aplicar(proveedor: &CssProvider, ajustes: &Ajustes) {
    let paleta = match tema_real(ajustes.tema) {
        2 => include_str!("../estilos/claro.css"),
        3 => include_str!("../estilos/azul-noche.css"),
        4 => include_str!("../estilos/verde-bosque.css"),
        5 => include_str!("../estilos/alto-contraste.css"),
        _ => include_str!("../estilos/grafito.css"),
    };
    let definiciones = paleta
        .lines()
        .filter(|l| l.starts_with("@define-color"))
        .collect::<Vec<_>>()
        .join("\n");
    proveedor.load_from_data(&format!("{}\n{}", include_str!("estilo.css"), definiciones));
}
pub fn crear() -> (CssProvider, GBox) {
    let proveedor = CssProvider::new();
    let prefs = Rc::new(RefCell::new(cargar()));
    if prefs.borrow().tema >= NOMBRES.len() {
        prefs.borrow_mut().tema = 0;
    }
    aplicar(&proveedor, &prefs.borrow());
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
    let h = Label::builder()
        .label("Apariencia")
        .xalign(0.)
        .css_classes(["gea-page-title"])
        .build();
    p.append(&h);
    let bajada=Label::builder().label("Elige el aspecto de Gea, incluidos los botones de ventana. No cambia el tema de las demás aplicaciones.").xalign(0.).wrap(true).build();
    p.append(&bajada);
    let tarjeta = GBox::new(Orientation::Vertical, 10);
    tarjeta.add_css_class("gea-card");
    let l = Label::builder()
        .label("Paleta de interfaz")
        .xalign(0.)
        .css_classes(["gea-card-title"])
        .build();
    tarjeta.append(&l);
    let lista = DropDown::from_strings(NOMBRES);
    lista.set_selected(prefs.borrow().tema as u32);
    tarjeta.append(&lista);
    let estado = Label::builder()
        .label("El aspecto se conserva entre sesiones.")
        .xalign(0.)
        .wrap(true)
        .build();
    estado.add_css_class("dim-label");
    tarjeta.append(&estado);
    p.append(&tarjeta);
    let p2 = proveedor.clone();
    let a = prefs.clone();
    lista.connect_selected_notify(move |l| {
        a.borrow_mut().tema = l.selected() as usize;
        aplicar(&p2, &a.borrow());
        if let Err(e) = gea::biblioteca::guardar_json(&ruta(), &*a.borrow()) {
            estado.set_label(&format!("No se pudo guardar: {e}"));
        } else {
            estado.set_label("Apariencia guardada.");
        }
    });
    if let Some(s) = gtk4::Settings::default() {
        let a = prefs.clone();
        let p = proveedor.clone();
        s.connect_gtk_theme_name_notify(move |_| {
            if a.borrow().tema == 0 {
                aplicar(&p, &a.borrow());
            }
        });
        let a = prefs.clone();
        let p = proveedor.clone();
        s.connect_gtk_application_prefer_dark_theme_notify(move |_| {
            if a.borrow().tema == 0 {
                aplicar(&p, &a.borrow());
            }
        });
    }
    (proveedor, p)
}
