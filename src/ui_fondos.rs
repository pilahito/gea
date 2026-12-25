//! Sub-pestaña GTK4 «Fondos» (estilo Wallpaper Engine) integrada en `Personalizar`.
//! Usa `gea::fondos` para gestionar imágenes (`awww`/`swww`), vídeos/GIFs GPU (`mpvpaper`)
//! y escenas de Steam Workshop (`linux-wallpaperengine`), con auto-pausa en juegos.

use gea::fondos::{self, ConfigFondos, ItemFondo, TipoFondo};
use gea::idioma::tr;
use gtk4::{
    glib, prelude::*, Adjustment, Box as GBox, Button, CheckButton, DropDown, Entry, FlowBox,
    Label, Orientation, Picture, ScrolledWindow, SpinButton,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

fn texto(s: &str) -> Label {
    Label::builder().label(s).xalign(0.0).wrap(true).build()
}

fn secundario(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("dim-label");
    l
}

fn fondo_bg<T: Send + 'static>(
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum FiltroTipo {
    Todos,
    Animados,
    Imagenes,
}

fn carpetas_completas(cfg: &ConfigFondos) -> Vec<PathBuf> {
    let mut out = fondos::carpetas_predeterminadas();
    for c in &cfg.carpetas_extra {
        if !out.iter().any(|x| x == c) {
            out.push(c.clone());
        }
    }
    out
}

fn miniatura(item: &ItemFondo) -> Picture {
    let pic = Picture::new();
    pic.set_size_request(-1, 112);
    pic.set_can_shrink(true);
    pic.add_css_class("gea-preview-box");
    if item.tipo == TipoFondo::Imagen {
        pic.set_filename(Some(&item.ruta));
    } else if item.tipo == TipoFondo::EscenaWallpaperEngine {
        for cand in ["preview.jpg", "preview.png", "preview.gif"] {
            let p = item.ruta.join(cand);
            if p.is_file() {
                pic.set_filename(Some(&p));
                break;
            }
        }
    }
    pic
}

pub fn panel_fondos() -> GBox {
    let raiz = GBox::new(Orientation::Vertical, 12);
    raiz.set_margin_top(16);
    raiz.set_margin_bottom(18);
    raiz.set_margin_start(24);
    raiz.set_margin_end(24);

    let tit = texto(tr("wall.titulo"));
    tit.add_css_class("gea-page-title");
    raiz.append(&tit);
    raiz.append(&secundario(tr("wall.sub")));

    let motores = fondos::detectar_motores();
    let motores_txt = if motores.is_empty() {
        tr("wall.sin_motores").to_string()
    } else {
        motores
            .iter()
            .map(|m| m.nombre())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let barra_motores = secundario(&format!("{}: {motores_txt}", tr("wall.motores")));
    raiz.append(&barra_motores);

    let ruta_cfg = fondos::ruta_config();
    let cfg = Rc::new(RefCell::new(fondos::cargar_en(&ruta_cfg)));
    let items: Rc<RefCell<Vec<ItemFondo>>> = Rc::new(RefCell::new(Vec::new()));
    let filtro = Rc::new(Cell::new(FiltroTipo::Todos));

    // Tarjeta de controles de reproducción
    let card_ctrl = GBox::new(Orientation::Vertical, 10);
    card_ctrl.add_css_class("gea-card");

    let fila1 = GBox::new(Orientation::Horizontal, 10);
    let salidas = fondos::listar_monitores();
    let etiquetas_mon: Vec<String> = salidas
        .iter()
        .map(|s| {
            if s == "*" {
                tr("wall.todos_monitores").to_string()
            } else {
                s.clone()
            }
        })
        .collect();
    let refs_mon: Vec<&str> = etiquetas_mon.iter().map(String::as_str).collect();
    let dd_mon = DropDown::from_strings(&refs_mon);
    if let Some(pos) = salidas.iter().position(|s| s == &cfg.borrow().monitor) {
        dd_mon.set_selected(pos as u32);
    }
    let adj_fps = Adjustment::new(cfg.borrow().fps_limite as f64, 10.0, 60.0, 5.0, 10.0, 0.0);
    let spin_fps = SpinButton::new(Some(&adj_fps), 5.0, 0);
    let btn_recargar = Button::with_label(tr("wall.recargar"));
    let btn_detener = Button::with_label(tr("wall.detener"));
    btn_detener.add_css_class("destructive-action");

    fila1.append(&secundario(tr("wall.monitor")));
    fila1.append(&dd_mon);
    fila1.append(&secundario(tr("wall.fps")));
    fila1.append(&spin_fps);
    fila1.append(&btn_recargar);
    fila1.append(&btn_detener);
    card_ctrl.append(&fila1);

    let fila2 = GBox::new(Orientation::Horizontal, 14);
    let cb_mute = CheckButton::with_label(tr("wall.silenciar"));
    cb_mute.set_active(cfg.borrow().silenciar);
    let cb_loop = CheckButton::with_label(tr("wall.bucle"));
    cb_loop.set_active(cfg.borrow().bucle);
    let cb_pausa = CheckButton::with_label(tr("wall.auto_pausa"));
    cb_pausa.set_active(cfg.borrow().auto_pausa_juegos);
    fila2.append(&cb_mute);
    fila2.append(&cb_loop);
    fila2.append(&cb_pausa);
    card_ctrl.append(&fila2);

    let fila_dir = GBox::new(Orientation::Horizontal, 8);
    let entry_dir = Entry::builder()
        .placeholder_text(tr("wall.carpeta_hint"))
        .hexpand(true)
        .build();
    let btn_add_dir = Button::with_label(tr("wall.anadir"));
    fila_dir.append(&entry_dir);
    fila_dir.append(&btn_add_dir);
    card_ctrl.append(&fila_dir);
    card_ctrl.append(&secundario(tr("wall.nota_capas")));
    raiz.append(&card_ctrl);

    let estado = secundario("");
    raiz.append(&estado);

    // Filtros tipo pill
    let fila_filtro = GBox::new(Orientation::Horizontal, 6);
    let mut btns_f = Vec::new();
    for (ft, lbl) in [
        (FiltroTipo::Todos, tr("wall.filtro_todos")),
        (FiltroTipo::Animados, tr("wall.filtro_animados")),
        (FiltroTipo::Imagenes, tr("wall.filtro_imagenes")),
    ] {
        let b = Button::with_label(lbl);
        b.add_css_class("gea-pill");
        if ft == FiltroTipo::Todos {
            b.add_css_class("suggested-action");
        }
        fila_filtro.append(&b);
        btns_f.push((ft, b));
    }
    raiz.append(&fila_filtro);

    let grilla = FlowBox::new();
    grilla.set_selection_mode(gtk4::SelectionMode::None);
    grilla.set_homogeneous(true);
    grilla.set_min_children_per_line(2);
    grilla.set_max_children_per_line(3);
    grilla.set_column_spacing(12);
    grilla.set_row_spacing(12);
    grilla.set_valign(gtk4::Align::Start);

    let scroll = ScrolledWindow::builder()
        .child(&grilla)
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    raiz.append(&scroll);

    let sincronizar_cfg = {
        let cfg = cfg.clone();
        let dd_mon = dd_mon.clone();
        let salidas = salidas.clone();
        let spin_fps = spin_fps.clone();
        let cb_mute = cb_mute.clone();
        let cb_loop = cb_loop.clone();
        let cb_pausa = cb_pausa.clone();
        let ruta_cfg = ruta_cfg.clone();
        Rc::new(move || {
            let mut c = cfg.borrow_mut();
            c.monitor = salidas
                .get(dd_mon.selected() as usize)
                .cloned()
                .unwrap_or_else(|| "*".into());
            c.fps_limite = spin_fps.value().round() as u32;
            c.silenciar = cb_mute.is_active();
            c.bucle = cb_loop.is_active();
            c.auto_pausa_juegos = cb_pausa.is_active();
            let _ = fondos::guardar_en(&ruta_cfg, &c);
        })
    };

    let pintar: Rc<dyn Fn()> = Rc::new({
        let grilla = grilla.clone();
        let items = items.clone();
        let filtro = filtro.clone();
        let cfg = cfg.clone();
        let estado = estado.clone();
        let sync = sincronizar_cfg.clone();
        let ruta_cfg = ruta_cfg.clone();
        move || {
            while let Some(child) = grilla.first_child() {
                grilla.remove(&child);
            }
            let f = filtro.get();
            let lista: Vec<_> = items
                .borrow()
                .iter()
                .filter(|it| match f {
                    FiltroTipo::Todos => true,
                    FiltroTipo::Animados => it.tipo.es_animado(),
                    FiltroTipo::Imagenes => it.tipo == TipoFondo::Imagen,
                })
                .cloned()
                .collect();
            if lista.is_empty() {
                let c = GBox::new(Orientation::Vertical, 6);
                c.add_css_class("gea-card");
                c.append(&secundario(tr("wall.vacio")));
                grilla.insert(&c, -1);
                return;
            }
            for item in lista.into_iter().take(60) {
                let card = GBox::new(Orientation::Vertical, 6);
                card.add_css_class("gea-card");
                card.set_hexpand(true);
                card.append(&miniatura(&item));

                let nom = texto(&item.nombre);
                nom.add_css_class("gea-card-title");
                nom.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                nom.set_wrap(false);
                card.append(&nom);

                let tipo_lbl = match item.tipo {
                    TipoFondo::Video => tr("wall.tipo_video"),
                    TipoFondo::Gif => tr("wall.tipo_gif"),
                    TipoFondo::Imagen => tr("wall.tipo_imagen"),
                    TipoFondo::EscenaWallpaperEngine => tr("wall.tipo_we"),
                };
                card.append(&secundario(&format!("{tipo_lbl} · {}", item.carpeta)));

                let btn = Button::with_label(if item.tipo.es_animado() {
                    tr("wall.reproducir")
                } else {
                    tr("wall.aplicar")
                });
                btn.add_css_class("suggested-action");
                let it_c = item.clone();
                let cfg_c = cfg.clone();
                let est_c = estado.clone();
                let sync_c = sync.clone();
                let rcfg = ruta_cfg.clone();
                btn.connect_clicked(move |b| {
                    sync_c();
                    let mut copia_cfg = cfg_c.borrow().clone();
                    b.set_sensitive(false);
                    let it_bg = it_c.clone();
                    let b2 = b.clone();
                    let est2 = est_c.clone();
                    let cfg2 = cfg_c.clone();
                    let rcfg2 = rcfg.clone();
                    fondo_bg(
                        move || {
                            let res = fondos::aplicar_fondo(&it_bg, &mut copia_cfg);
                            (res, copia_cfg)
                        },
                        move |(res, nueva_cfg)| {
                            b2.set_sensitive(true);
                            match res {
                                Ok(msg) => {
                                    *cfg2.borrow_mut() = nueva_cfg;
                                    let _ = fondos::guardar_en(&rcfg2, &cfg2.borrow());
                                    est2.set_label(&msg);
                                }
                                Err(e) => est2.set_label(&e),
                            }
                        },
                    );
                });
                card.append(&btn);
                grilla.insert(&card, -1);
            }
        }
    });

    let escanear: Rc<dyn Fn()> = Rc::new({
        let cfg = cfg.clone();
        let items = items.clone();
        let pintar = pintar.clone();
        let estado = estado.clone();
        move || {
            let carpetas = carpetas_completas(&cfg.borrow());
            let items2 = items.clone();
            let p2 = pintar.clone();
            let est2 = estado.clone();
            fondo_bg(
                move || fondos::escanear_fondos(&carpetas),
                move |res| {
                    let n = res.len();
                    *items2.borrow_mut() = res;
                    est2.set_label(&format!("{n} fondos detectados"));
                    p2();
                },
            );
        }
    });

    let btns_rc = Rc::new(btns_f);
    for (ft, b) in btns_rc.iter() {
        let ft_sel = *ft;
        let f_cell = filtro.clone();
        let lista_b = btns_rc.clone();
        let p = pintar.clone();
        b.connect_clicked(move |_| {
            f_cell.set(ft_sel);
            for (otro, ob) in lista_b.iter() {
                if *otro == ft_sel {
                    ob.add_css_class("suggested-action");
                } else {
                    ob.remove_css_class("suggested-action");
                }
            }
            p();
        });
    }

    {
        let e = escanear.clone();
        btn_recargar.connect_clicked(move |_| e());
    }
    {
        let cfg_c = cfg.clone();
        let est_c = estado.clone();
        let rcfg = ruta_cfg.clone();
        btn_detener.connect_clicked(move |b| {
            b.set_sensitive(false);
            let mut copia = cfg_c.borrow().clone();
            let b2 = b.clone();
            let est2 = est_c.clone();
            let cfg2 = cfg_c.clone();
            let rcfg2 = rcfg.clone();
            fondo_bg(
                move || {
                    let r = fondos::restaurar_anterior(&mut copia);
                    (r, copia)
                },
                move |(r, nueva_cfg)| {
                    b2.set_sensitive(true);
                    match r {
                        Ok(msg) => {
                            *cfg2.borrow_mut() = nueva_cfg;
                            let _ = fondos::guardar_en(&rcfg2, &cfg2.borrow());
                            est2.set_label(&msg);
                        }
                        Err(e) => est2.set_label(&e),
                    }
                },
            );
        });
    }
    {
        let cfg_c = cfg.clone();
        let rcfg = ruta_cfg.clone();
        let esc = escanear.clone();
        let est = estado.clone();
        btn_add_dir.connect_clicked(move |_| {
            let txt = entry_dir.text().trim().to_string();
            let p = PathBuf::from(&txt);
            if txt.is_empty() || !p.is_absolute() || !p.is_dir() {
                est.set_label("Indica una carpeta absoluta existente.");
                return;
            }
            {
                let mut c = cfg_c.borrow_mut();
                if !c.carpetas_extra.iter().any(|x| x == &p) {
                    c.carpetas_extra.push(p);
                }
                let _ = fondos::guardar_en(&rcfg, &c);
            }
            entry_dir.set_text("");
            esc();
        });
    }

    escanear();
    raiz
}
