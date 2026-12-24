//! Interfaz GTK4 para `Arranque (SDDM)` (pestaña directa en `Personalizar`) y
//! `Opciones avanzadas` (junto a `Acerca de Gea` en `Sistema`, sin duplicar controles).

use gea::arranque::{self, TemaSddm};
use gtk4::{prelude::*, Box as GBox, Button, Label, Orientation};

fn texto(s: &str) -> Label {
    Label::builder()
        .label(s)
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build()
}

fn secundario(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("gea-muted");
    l
}

/// Panel reutilizable de gestión de pantalla de inicio de sesión SDDM (usado en `Personalizar`).
pub fn panel_sddm() -> GBox {
    let cont = GBox::new(Orientation::Vertical, 12);
    cont.set_margin_top(16);
    cont.set_margin_bottom(16);
    cont.set_margin_start(24);
    cont.set_margin_end(24);

    let tit = texto("Inicio de sesión · SDDM");
    tit.add_css_class("gea-page-title");
    cont.append(&tit);

    let est_sddm = arranque::detectar_estado_sddm();
    let resumen = texto(&format!(
        "SDDM instalado: {} · Tema actual: {}",
        if est_sddm.sddm_instalado {
            "Sí"
        } else {
            "No detectado"
        },
        est_sddm
            .tema_actual
            .as_deref()
            .unwrap_or("por defecto / no definido")
    ));
    resumen.add_css_class("gea-card");
    cont.append(&resumen);

    let estado = secundario(
        "Gea nunca ejecuta sudo en segundo plano. Al elegir un tema se guarda copia previa en $XDG_DATA_HOME/gea/sddm-backups/ y se muestra el comando seguro para aplicarlo o restaurarlo.",
    );
    cont.append(&estado);

    let b_rest = Button::with_label("Preparar restauración del respaldo previo");
    b_rest.set_halign(gtk4::Align::Start);
    {
        let est_lbl = estado.clone();
        b_rest.connect_clicked(move |_| {
            match arranque::ultimo_respaldo_sddm(&arranque::dir_respaldos_sddm()) {
                Some(r) => {
                    let anterior = r.tema_anterior.as_deref().unwrap_or("breeze");
                    match arranque::comandos_aplicar_sddm(anterior) {
                        Ok(cmd) => est_lbl.set_label(&format!(
                            "Respaldo encontrado (tema anterior: «{anterior}»). Comando para restaurar:\n{cmd}"
                        )),
                        Err(e) => est_lbl.set_label(&e),
                    }
                }
                None => est_lbl.set_label("Todavía no hay respaldos SDDM guardados en Gea."),
            }
        });
    }
    cont.append(&b_rest);

    if !est_sddm.temas_locales.is_empty() {
        let h = texto("Temas SDDM detectados localmente");
        h.add_css_class("gea-card-title");
        cont.append(&h);
        for t in est_sddm.temas_locales {
            cont.append(&tarjeta_sddm(
                t,
                est_sddm.tema_actual.clone(),
                estado.clone(),
            ));
        }
    }

    let h_cur =
        texto("Estilos SDDM curados (cristal esmerilado, fondos animados, anime/temporada)");
    h_cur.add_css_class("gea-card-title");
    cont.append(&h_cur);
    for t in arranque::catalogo_estilos_sddm() {
        cont.append(&tarjeta_sddm(
            t,
            est_sddm.tema_actual.clone(),
            estado.clone(),
        ));
    }

    cont
}

fn tarjeta_sddm(t: TemaSddm, tema_actual: Option<String>, estado: Label) -> GBox {
    let card = GBox::new(Orientation::Vertical, 6);
    card.add_css_class("gea-card");
    let cab = GBox::new(Orientation::Horizontal, 8);
    let tit = texto(&t.nombre);
    tit.add_css_class("gea-card-title");
    tit.set_hexpand(true);
    let badge = Label::new(Some(&t.origen));
    badge.add_css_class("gea-pill");
    cab.append(&tit);
    cab.append(&badge);
    card.append(&cab);
    card.append(&secundario(&t.estilo));
    card.append(&texto(&t.descripcion));

    let fila = GBox::new(Orientation::Horizontal, 8);
    let btn_prep = Button::with_label("Preparar cambio seguro");
    btn_prep.add_css_class("suggested-action");
    {
        let id = t.id.clone();
        let act = tema_actual.clone();
        let est = estado.clone();
        btn_prep.connect_clicked(move |_| {
            let contenido_prev = act
                .as_deref()
                .and_then(|a| arranque::generar_snippet_sddm(a).ok());
            match (
                arranque::guardar_respaldo_sddm(
                    &arranque::dir_respaldos_sddm(),
                    act.as_deref(),
                    contenido_prev.as_deref(),
                ),
                arranque::comandos_aplicar_sddm(&id),
            ) {
                (Ok(resp), Ok(cmd)) => est.set_label(&format!(
                    "Respaldo guardado en {}.\nEjecuta en tu terminal para aplicar «{id}»:\n{cmd}",
                    resp.display()
                )),
                (Err(e), _) | (_, Err(e)) => est.set_label(&format!("Error: {e}")),
            }
        });
    }
    fila.append(&btn_prep);
    if let Some(url) = &t.url_proyecto {
        if url.starts_with("https://") {
            fila.append(&gtk4::LinkButton::with_label(url, "Abrir proyecto"));
        }
    }
    card.append(&fila);
    card
}

/// Bloque compacto `Opciones avanzadas` junto a `Acerca de Gea` en `Sistema`.
/// Solo incluye herramientas específicas de sistema avanzado (sin duplicar las pestañas de `Personalizar`).
pub fn bloque_opciones_avanzadas() -> GBox {
    let card = GBox::new(Orientation::Vertical, 8);
    card.add_css_class("gea-card");
    let tit = texto("Opciones avanzadas");
    tit.add_css_class("gea-card-title");
    card.append(&tit);
    card.append(&secundario(
        "Docks, Atajos, Arranque (SDDM) y Diversión ahora tienen pestaña directa en «Personalizar». Aquí quedan los apartados avanzados de sistema.",
    ));

    let exp = gtk4::Expander::new(Some(
        "Mostrar herramientas avanzadas (Calendarios, Widgets, Fondos dinámicos y Scripts)",
    ));
    exp.set_expanded(false);
    let cont = GBox::new(Orientation::Vertical, 8);
    cont.set_margin_top(8);

    for (titulo, desc) in [
        (
            "Calendarios personalizados",
            "Widgets de calendario de escritorio/shell para Quickshell, EWW y Plasma.",
        ),
        (
            "Widgets comunitarios avanzados",
            "Relojes personalizados / estilo booru, clima pixel-art, monitores de sistema e islas flotantes.",
        ),
        (
            "Fondos animados y dinámicos",
            "Cielos en tiempo real, estanques y escenas animadas con pausa automática en juegos.",
        ),
        (
            "Scripts y ajustes finos del sistema",
            "Inspección segura de hooks locales, capas de hardware y utilidades de diagnóstico.",
        ),
    ] {
        let fila = GBox::new(Orientation::Vertical, 2);
        let t = texto(titulo);
        t.add_css_class("heading");
        fila.append(&t);
        fila.append(&secundario(desc));
        cont.append(&fila);
    }

    let fila_btn = GBox::new(Orientation::Horizontal, 8);
    let btn_ia = Button::with_label("Abrir IA local / MCP");
    btn_ia.add_css_class("suggested-action");
    btn_ia.connect_clicked(crate::ui_ia::abrir_dialogo_ia_local);
    fila_btn.append(&btn_ia);
    cont.append(&fila_btn);

    exp.set_child(Some(&cont));
    card.append(&exp);
    card
}
