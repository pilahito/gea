//! Panel de auditoría de componentes, con interfaz localizada sin servicios externos.
use gea::{
    componentes::{self, Estado, Informe},
    idioma::{self, Idioma},
};
use gtk4::{
    glib, prelude::*, Box as GBox, Button, DropDown, Entry, Label, Orientation, ScrolledWindow,
    TextView,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
fn etiqueta(t: &str) -> Label {
    Label::builder().label(t).xalign(0.).wrap(true).build()
}
fn fondo<F, R>(f: F, fin: impl FnOnce(R) + 'static)
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    let mut fin = Some(fin);
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        match rx.try_recv() {
            Ok(v) => {
                if let Some(f) = fin.take() {
                    f(v)
                };
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        }
    });
}
pub fn crear() -> GBox {
    let idioma = Rc::new(Cell::new(if idioma::ruta_ajustes().exists() {
        Idioma::desde(&idioma::cargar_ajustes().idioma).unwrap_or_else(idioma::idioma_sistema)
    } else {
        idioma::idioma_sistema()
    }));
    let informe = Rc::new(RefCell::new(None::<Informe>));
    let p = GBox::new(Orientation::Vertical, 12);
    for f in [
        GBox::set_margin_top,
        GBox::set_margin_bottom,
        GBox::set_margin_start,
        GBox::set_margin_end,
    ] {
        f(&p, 20);
    }
    let titulo = etiqueta("");
    titulo.add_css_class("gea-page-title");
    p.append(&titulo);
    let desc = etiqueta("");
    p.append(&desc);
    let selector = DropDown::from_strings(&["Español", "English", "Português", "Français"]);
    selector.set_selected(
        Idioma::TODOS
            .iter()
            .position(|v| *v == idioma.get())
            .unwrap_or(0) as u32,
    );
    p.append(&selector);
    let ruta = Entry::builder().hexpand(true).build();
    p.append(&ruta);
    let fila = GBox::new(Orientation::Horizontal, 6);
    let examinar = Button::with_label("");
    let elegir = Button::with_label("");
    examinar.add_css_class("suggested-action");
    fila.append(&elegir);
    fila.append(&examinar);
    p.append(&fila);
    let vivo = Button::with_label("");
    p.append(&vivo);
    let estado = etiqueta("");
    estado.add_css_class("dim-label");
    p.append(&estado);
    let salida = TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk4::WrapMode::WordChar)
        .build();
    let scroll = ScrolledWindow::builder()
        .child(&salida)
        .min_content_height(230)
        .vexpand(true)
        .build();
    p.append(&scroll);
    let activar = Button::with_label("");
    activar.set_sensitive(false);
    p.append(&activar);
    let actualizar: Rc<dyn Fn()> = Rc::new({
        let (idioma, informe, titulo, desc, ruta, examinar, elegir, vivo, salida, activar) = (
            idioma.clone(),
            informe.clone(),
            titulo.clone(),
            desc.clone(),
            ruta.clone(),
            examinar.clone(),
            elegir.clone(),
            vivo.clone(),
            salida.clone(),
            activar.clone(),
        );
        move || {
            let l = idioma.get();
            titulo.set_label(l.elegir(
                "Componentes del tema",
                "Theme components",
                "Componentes do tema",
                "Composants du thème",
            ));
            desc.set_label(l.elegir("Detecta el dock, los botones y la barra de tareas sin ejecutar dotfiles ni usar IA.","Detect the dock, window controls and taskbar without executing dotfiles or using AI.","Deteta o dock, os botões e a barra de tarefas sem executar dotfiles nem usar IA.","Détecte le dock, les boutons et la barre des tâches sans exécuter les dotfiles ni utiliser d’IA."));
            ruta.set_placeholder_text(Some(l.elegir(
                "Carpeta del tema descargado",
                "Downloaded theme directory",
                "Pasta do tema descarregado",
                "Dossier du thème téléchargé",
            )));
            examinar.set_label(l.elegir(
                "Analizar tema",
                "Scan theme",
                "Analisar tema",
                "Analyser le thème",
            ));
            elegir.set_label(l.elegir(
                "Elegir carpeta",
                "Choose folder",
                "Escolher pasta",
                "Choisir un dossier",
            ));
            vivo.set_label(l.elegir(
                "Comprobar sesión actual",
                "Check current session",
                "Verificar sessão atual",
                "Vérifier la session",
            ));
            activar.set_label(l.elegir(
                "Activar dock nativo de Vitreus",
                "Enable native Vitreus dock",
                "Ativar dock nativo Vitreus",
                "Activer le dock Vitreus",
            ));
            if let Some(i) = &*informe.borrow() {
                salida.buffer().set_text(&i.texto(l));
                activar.set_sensitive(
                    i.dock.estado == Estado::Inactivo && i.shells.iter().any(|s| s == "Vitreus"),
                )
            } else {
                salida.buffer().set_text(l.elegir(
                    "Elige un tema o comprueba el escritorio actual.",
                    "Choose a theme or check the current desktop.",
                    "Escolhe um tema ou verifica o ambiente atual.",
                    "Choisissez un thème ou vérifiez le bureau actuel.",
                ));
                activar.set_sensitive(false)
            }
        }
    });
    actualizar();
    let (a, i, st) = (actualizar.clone(), idioma.clone(), estado.clone());
    selector.connect_selected_notify(move |d| {
        if let Some(l) = Idioma::TODOS.get(d.selected() as usize).copied() {
            i.set(l);
            if let Err(e) = idioma::guardar_idioma(l) {
                st.set_label(&e)
            } else {
                st.set_label("")
            };
            a()
        }
    });
    let campo = ruta.clone();
    let lang = idioma.clone();
    elegir.connect_clicked(move |b| {
        let l = lang.get();
        let dialog = gtk4::FileChooserNative::builder()
            .title(l.elegir(
                "Elegir carpeta",
                "Choose folder",
                "Escolher pasta",
                "Choisir un dossier",
            ))
            .action(gtk4::FileChooserAction::SelectFolder)
            .build();
        if let Some(w) = b.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
            dialog.set_transient_for(Some(&w));
        }
        let campo = campo.clone();
        dialog.connect_response(move |d, r| {
            if r == gtk4::ResponseType::Accept {
                if let Some(p) = d.file().and_then(|f| f.path()) {
                    campo.set_text(&p.to_string_lossy());
                }
            }
            d.destroy();
        });
        dialog.show();
    });
    let correr: Rc<dyn Fn(Option<String>)> = Rc::new({
        let (a, i, lang, st, b1, b2, act) = (
            actualizar.clone(),
            informe.clone(),
            idioma.clone(),
            estado.clone(),
            examinar.clone(),
            vivo.clone(),
            activar.clone(),
        );
        move |path| {
            b1.set_sensitive(false);
            b2.set_sensitive(false);
            act.set_sensitive(false);
            st.set_label(
                lang.get()
                    .elegir("Analizando…", "Scanning…", "A analisar…", "Analyse…"),
            );
            let (a, i, lang, st, b1, b2) = (
                a.clone(),
                i.clone(),
                lang.clone(),
                st.clone(),
                b1.clone(),
                b2.clone(),
            );
            fondo(
                move || {
                    if let Some(p) = path {
                        componentes::analizar(std::path::Path::new(&p))
                    } else {
                        Ok(componentes::sesion())
                    }
                },
                move |r| {
                    match r {
                        Ok(r) => {
                            *i.borrow_mut() = Some(r);
                            a();
                            st.set_label(lang.get().elegir(
                                "Análisis finalizado",
                                "Scan complete",
                                "Análise concluída",
                                "Analyse terminée",
                            ))
                        }
                        Err(e) => {
                            *i.borrow_mut() = None;
                            a();
                            st.set_label(&e)
                        }
                    }
                    b1.set_sensitive(true);
                    b2.set_sensitive(true);
                },
            );
        }
    });
    let r = correr.clone();
    examinar.connect_clicked(move |_| r(Some(ruta.text().trim().into())));
    let r = correr.clone();
    vivo.connect_clicked(move |_| r(None));
    let lang = idioma.clone();
    let st = estado.clone();
    let r = correr.clone();
    activar.connect_clicked(move|b|{
        let l=lang.get();let d=gtk4::MessageDialog::builder().modal(true).text(l.elegir("¿Activar dock de Vitreus?","Enable Vitreus dock?","Ativar dock Vitreus?","Activer le dock Vitreus ?"))
            .secondary_text(l.elegir("Vitreus actualizará dock-pins.json; Gea hará una copia previa. No instala otro dock ni modifica Hyprland.","Vitreus updates dock-pins.json; Gea backs it up first. No additional dock or Hyprland changes.","Vitreus atualizará dock-pins.json; Gea cria uma cópia. Não instala outro dock nem altera Hyprland.","Vitreus met à jour dock-pins.json ; Gea sauvegarde le fichier. Aucun autre dock ni changement de Hyprland."))
            .buttons(gtk4::ButtonsType::YesNo).build();
        if let Some(w)=b.root().and_then(|r|r.downcast::<gtk4::Window>().ok()){d.set_transient_for(Some(&w));}
        let (st,r,b)=(st.clone(),r.clone(),b.clone());
        d.connect_response(move|d,resp|{d.close();if resp==gtk4::ResponseType::Yes{b.set_sensitive(false);let (st,r)=(st.clone(),r.clone());fondo(componentes::activar_vitreus,move|res|match res{Ok(())=>r(None),Err(e)=>st.set_label(&e)})}});d.present();
    });
    p
}
