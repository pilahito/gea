//! Dock de Gea: franja pequeña abajo en el centro de la pantalla, con los mismos colores
//! de la hoja de estilos. Solo se compila con `cargo build --features dock --bin gea-dock`.

use gtk4::prelude::*;
use gtk4::{glib, Application, ApplicationWindow, Box as GBox, Button, Orientation};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("io.pilahito.GeaDock")
        .build();
    app.connect_activate(|app| {
        aplicar_estilo();
        let ventana = ApplicationWindow::builder().application(app).build();
        // Capa superior anclada solo al borde inferior: sin anclar izquierda ni derecha,
        // el dock queda centrado horizontalmente.
        ventana.init_layer_shell();
        ventana.set_layer(Layer::Top);
        ventana.set_anchor(Edge::Bottom, true);
        ventana.set_margin(Edge::Bottom, 12);

        let fila = GBox::new(Orientation::Horizontal, 8);
        fila.add_css_class("gea-dock");
        let abrir = Button::with_label("Gea");
        abrir.set_tooltip_text(Some("Abrir Gea"));
        abrir.connect_clicked(|_| {
            let _ = std::process::Command::new("gea").spawn();
        });
        fila.append(&abrir);
        ventana.set_child(Some(&fila));
        ventana.present();
    });
    app.run_with_args(&["gea-dock"])
}

/// Misma hoja de estilos que la ventana principal, para que el dock tenga sus colores.
fn aplicar_estilo() {
    let proveedor = gtk4::CssProvider::new();
    proveedor.load_from_data(include_str!("../estilo.css"));
    if let Some(pantalla) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &pantalla,
            &proveedor,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        // Colores del dotfiles (los genera Gea al instalar). Si no existe, vale el estilo de Gea.
        let ruta = gea::biblioteca::ruta_datos().with_file_name("decoracion").join("dock.css");
        if ruta.is_file() {
            let del_dotfiles = gtk4::CssProvider::new();
            del_dotfiles.load_from_path(&ruta);
            gtk4::style_context_add_provider_for_display(
                &pantalla,
                &del_dotfiles,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        }
    }
}
