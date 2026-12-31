//! Sub-pestaña GTK4 «Fondos» (estilo Wallpaper Engine multi-pestaña) integrada en `Personalizar`.
//! Pestañas: Biblioteca · Animados · Imágenes · Presentación · Efectos · Steam Workshop · Online.

use gea::fondos::{
    self, ConfigFondos, EstiloFondoGenerado, FondoOnline, ItemFondo, ParamsGenerarFondo, TipoFondo,
    TRANSICIONES_VALIDAS,
};
use gea::idioma::tr;
use gea::{juego, previews, rutas};
use gtk4::{
    glib, prelude::*, Adjustment, Box as GBox, Button, CheckButton, DropDown, Entry, FlowBox,
    Label, Orientation, Picture, Scale, ScrolledWindow, SearchEntry, SpinButton, Stack,
};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

pub type CallbackPaleta = Rc<dyn Fn(PathBuf)>;
type SlotFn = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

fn texto(s: &str) -> Label {
    Label::builder().label(s).xalign(0.0).wrap(true).build()
}

fn secundario(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("dim-label");
    l
}

fn titulo_seccion(s: &str) -> Label {
    let l = texto(s);
    l.add_css_class("gea-card-title");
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

fn carpetas_completas(cfg: &ConfigFondos) -> Vec<PathBuf> {
    let mut out = fondos::carpetas_predeterminadas();
    for c in &cfg.carpetas_extra {
        if !out.iter().any(|x| x == c) {
            out.push(c.clone());
        }
    }
    out
}

/// Dos cuadrículas piden a la vez la misma miniatura: se crean de una en una.
static TURNO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Miniatura ligera de una imagen: cargar los originales (4K) congelaría la ventana. Se hacen
/// de una en una. Si no se puede crear, vale el original.
fn thumb_imagen_cache(ruta: &std::path::Path) -> PathBuf {
    let modificada = fs::metadata(ruta)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let clave = gea::sha256::sha256_bytes(format!("{}|{modificada}", ruta.display()).as_bytes());
    let dir = rutas::dir_previews();
    let dest = dir.join(format!("fondo-{}.jpg", &clave[..16.min(clave.len())]));
    let _turno = TURNO.lock();
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.is_file()) {
        return dest;
    }
    let _ = fs::create_dir_all(&dir);
    let tmp = dest.with_extension("tmp");
    let hecha = gtk4::gdk_pixbuf::Pixbuf::from_file_at_scale(ruta, 480, 270, true)
        .and_then(|p| p.savev(&tmp, "jpeg", &[("quality", "85")]))
        .is_ok();
    if hecha && fs::rename(&tmp, &dest).is_ok() {
        dest
    } else {
        ruta.to_path_buf()
    }
}

fn thumb_video_cache(item: &ItemFondo) -> Option<PathBuf> {
    let dir = rutas::dir_previews();
    let _ = fs::create_dir_all(&dir);
    let clave = gea::sha256::sha256_bytes(item.ruta.to_string_lossy().as_bytes());
    let dest = dir.join(format!("video-{}.jpg", &clave[..16.min(clave.len())]));
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    let _turno = TURNO.lock();
    if dest.is_file() {
        return Some(dest);
    }
    let tmp = dir.join(format!(".video-{}.tmp.jpg", &clave[..16.min(clave.len())]));
    let ok = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-ss",
            "1",
            "-i",
            &item.ruta.to_string_lossy(),
            "-vframes",
            "1",
            "-vf",
            "scale=480:-1",
            &tmp.to_string_lossy(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok && tmp.is_file() {
        if fs::rename(&tmp, &dest).is_ok() {
            return Some(dest);
        }
        let _ = fs::remove_file(&tmp);
    }
    None
}

fn crear_miniatura(item: &ItemFondo) -> gtk4::AspectFrame {
    let pic = Picture::new();
    pic.set_size_request(-1, 118);
    pic.set_can_shrink(true);
    pic.add_css_class("gea-preview-box");
    if item.tipo == TipoFondo::Imagen {
        let ruta = item.ruta.clone();
        let debil = pic.downgrade();
        fondo_bg(
            move || thumb_imagen_cache(&ruta),
            move |p| {
                if let Some(pic) = debil.upgrade() {
                    pic.set_filename(Some(&p));
                }
            },
        );
    } else if item.tipo == TipoFondo::Video {
        let it_bg = item.clone();
        let pic_c = pic.clone();
        fondo_bg(
            move || thumb_video_cache(&it_bg),
            move |opt| {
                if let Some(p) = opt {
                    pic_c.set_filename(Some(&p));
                }
            },
        );
    } else if item.tipo == TipoFondo::EscenaWallpaperEngine {
        for cand in ["preview.jpg", "preview.png", "preview.gif"] {
            let p = item.ruta.join(cand);
            if p.is_file() {
                pic.set_filename(Some(&p));
                break;
            }
        }
    }
    let frame = gtk4::AspectFrame::new(0.5, 0.5, 16.0 / 9.0, false);
    frame.set_child(Some(&pic));
    frame
}

fn crear_grilla() -> (FlowBox, ScrolledWindow) {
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
        .min_content_height(320)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    (grilla, scroll)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FiltroGrilla {
    Biblioteca,
    Animados,
    Imagenes,
    Workshop,
}

fn semilla_actual() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

fn ruta_thumb_cache(id: &str) -> PathBuf {
    rutas::dir_previews().join(format!("wallhaven-{id}.jpg"))
}

fn descargar_thumb_si_falta(id: &str, url: &str) -> Option<PathBuf> {
    let dest = ruta_thumb_cache(id);
    if dest.is_file() {
        return Some(dest);
    }
    let bytes = previews::descargar_preview_con_curl(url).ok()?;
    let dir = rutas::dir_previews();
    let _ = fs::create_dir_all(&dir);
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    let tmp = dir.join(format!(".wallhaven-{id}.tmp"));
    if fs::write(&tmp, &bytes).is_err() {
        return None;
    }
    if fs::rename(&tmp, &dest).is_err() {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    Some(dest)
}

#[derive(Clone)]
struct CtxFondos {
    cfg: Rc<RefCell<ConfigFondos>>,
    items: Rc<RefCell<Vec<ItemFondo>>>,
    ruta_cfg: PathBuf,
    estado: Label,
    texto_buscar: Rc<RefCell<String>>,
    coleccion: Rc<RefCell<String>>,
    solo_favoritos: Rc<Cell<bool>>,
    on_extraer_paleta: Option<CallbackPaleta>,
}

/// Tarjetas por cuadrícula; el resto se encuentra con el buscador.
const MAX_TARJETAS: usize = 72;

fn poblar_grilla(
    grilla: &FlowBox,
    filtro: FiltroGrilla,
    ctx: &CtxFondos,
    repintar_todo: &Rc<dyn Fn()>,
) {
    while let Some(child) = grilla.first_child() {
        grilla.remove(&child);
    }
    let query = ctx.texto_buscar.borrow().to_lowercase();
    let col_sel = ctx.coleccion.borrow().clone();
    let solo_fav = ctx.solo_favoritos.get();
    let activo_path = ctx.cfg.borrow().fondo_activo.clone();

    let lista: Vec<ItemFondo> = ctx
        .items
        .borrow()
        .iter()
        .filter(|it| match filtro {
            FiltroGrilla::Biblioteca => {
                if !col_sel.is_empty() && col_sel != "*" && it.carpeta != col_sel {
                    return false;
                }
                if solo_fav && !fondos::es_favorito(&ctx.cfg.borrow(), &it.id) {
                    return false;
                }
                if !query.is_empty() {
                    let hay = it.nombre.to_lowercase().contains(&query)
                        || it.carpeta.to_lowercase().contains(&query);
                    if !hay {
                        return false;
                    }
                }
                true
            }
            FiltroGrilla::Animados => matches!(it.tipo, TipoFondo::Video | TipoFondo::Gif),
            FiltroGrilla::Imagenes => it.tipo == TipoFondo::Imagen,
            FiltroGrilla::Workshop => it.tipo == TipoFondo::EscenaWallpaperEngine,
        })
        .cloned()
        .collect();

    if lista.is_empty() {
        let c = GBox::new(Orientation::Vertical, 6);
        c.add_css_class("gea-card");
        let msg = if filtro == FiltroGrilla::Workshop {
            tr("wall.workshop_vacio")
        } else {
            tr("wall.vacio")
        };
        c.append(&secundario(msg));
        grilla.insert(&c, -1);
        return;
    }

    let total = lista.len();
    for item in lista.into_iter().take(MAX_TARJETAS) {
        let card = GBox::new(Orientation::Vertical, 6);
        card.add_css_class("gea-card");
        card.add_css_class("gea-wall-card");
        if activo_path.as_ref() == Some(&item.ruta) {
            card.add_css_class("active");
        }
        card.set_hexpand(true);
        card.append(&crear_miniatura(&item));

        let fila_tit = GBox::new(Orientation::Horizontal, 6);
        let nom = texto(&item.nombre);
        nom.add_css_class("gea-card-title");
        nom.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        nom.set_wrap(false);
        nom.set_hexpand(true);
        fila_tit.append(&nom);

        if activo_path.as_ref() == Some(&item.ruta) {
            let badge = Label::new(Some(tr("wall.activo")));
            badge.add_css_class("gea-badge-ok");
            badge.add_css_class("gea-badge");
            fila_tit.append(&badge);
        }
        card.append(&fila_tit);

        let tipo_lbl = match item.tipo {
            TipoFondo::Video => tr("wall.tipo_video"),
            TipoFondo::Gif => tr("wall.tipo_gif"),
            TipoFondo::Imagen => tr("wall.tipo_imagen"),
            TipoFondo::EscenaWallpaperEngine => tr("wall.tipo_we"),
        };
        card.append(&secundario(&format!("{tipo_lbl} · {}", item.carpeta)));

        let fila_btn = GBox::new(Orientation::Horizontal, 6);
        let btn_aplicar = Button::with_label(if item.tipo.es_animado() {
            tr("wall.reproducir")
        } else {
            tr("wall.aplicar")
        });
        btn_aplicar.add_css_class("suggested-action");
        btn_aplicar.add_css_class("gea-cta");
        btn_aplicar.set_hexpand(true);
        {
            let it_c = item.clone();
            let ctx_c = ctx.clone();
            let rep = repintar_todo.clone();
            btn_aplicar.connect_clicked(move |b| {
                let mut copia_cfg = ctx_c.cfg.borrow().clone();
                b.set_sensitive(false);
                let b2 = b.clone();
                let ctx2 = ctx_c.clone();
                let rep2 = rep.clone();
                let it_bg = it_c.clone();
                fondo_bg(
                    move || {
                        let res = fondos::aplicar_fondo(&it_bg, &mut copia_cfg);
                        (res, copia_cfg)
                    },
                    move |(res, nueva_cfg)| {
                        b2.set_sensitive(true);
                        match res {
                            Ok(msg) => {
                                *ctx2.cfg.borrow_mut() = nueva_cfg;
                                let _ = fondos::guardar_en(&ctx2.ruta_cfg, &ctx2.cfg.borrow());
                                ctx2.estado.set_label(&msg);
                                rep2();
                            }
                            Err(e) => ctx2.estado.set_label(&e),
                        }
                    },
                );
            });
        }
        fila_btn.append(&btn_aplicar);

        let es_fav = fondos::es_favorito(&ctx.cfg.borrow(), &item.id);
        let btn_fav = Button::with_label(if es_fav {
            tr("wall.fav_ok")
        } else {
            tr("wall.fav_add")
        });
        {
            let id_c = item.id.clone();
            let ctx_c = ctx.clone();
            let rep = repintar_todo.clone();
            btn_fav.connect_clicked(move |_| {
                {
                    let mut c = ctx_c.cfg.borrow_mut();
                    fondos::alternar_favorito(&mut c, &id_c);
                    let _ = fondos::guardar_en(&ctx_c.ruta_cfg, &c);
                }
                rep();
            });
        }
        fila_btn.append(&btn_fav);
        card.append(&fila_btn);

        if item.tipo == TipoFondo::Imagen {
            if let Some(cb_paleta) = ctx.on_extraer_paleta.clone() {
                let btn_pal = Button::with_label(tr("wall.extraer_paleta"));
                let ruta_img = item.ruta.clone();
                btn_pal.connect_clicked(move |_| {
                    cb_paleta(ruta_img.clone());
                });
                card.append(&btn_pal);
            }
        }

        grilla.insert(&card, -1);
    }
    if total > MAX_TARJETAS {
        grilla.insert(
            &secundario(&format!(
                "{MAX_TARJETAS} / {total} · {}",
                gea::idioma::dos(
                    "usa el buscador para ver el resto",
                    "search to see the rest"
                )
            )),
            -1,
        );
    }
}

pub fn panel_fondos_con_paleta(on_extraer_paleta: Option<CallbackPaleta>) -> GBox {
    let raiz = GBox::new(Orientation::Vertical, 12);
    raiz.set_margin_top(16);
    raiz.set_margin_bottom(18);
    raiz.set_margin_start(24);
    raiz.set_margin_end(24);

    // Cabecera común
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

    let barra_global = GBox::new(Orientation::Horizontal, 8);
    let lbl_motores = secundario(&format!("{}: {motores_txt}", tr("wall.motores")));
    lbl_motores.set_hexpand(true);
    let btn_recargar = Button::with_label(tr("wall.recargar"));
    let btn_detener = Button::with_label(tr("wall.detener"));
    btn_detener.add_css_class("destructive-action");
    barra_global.append(&lbl_motores);
    if fondos::mandara_disponible() {
        let btn_mandara = Button::with_label(tr("wall.mandara_btn"));
        let est_ref = lbl_motores.clone();
        btn_mandara.connect_clicked(move |_| {
            if let Err(e) = fondos::abrir_mandara_studio_wallpaper() {
                est_ref.set_label(&e);
            }
        });
        barra_global.append(&btn_mandara);
    }
    barra_global.append(&btn_recargar);
    barra_global.append(&btn_detener);
    raiz.append(&barra_global);

    let estado = secundario("");
    raiz.append(&estado);

    let ruta_cfg = fondos::ruta_config();
    let cfg = Rc::new(RefCell::new(fondos::cargar_en(&ruta_cfg)));
    let ctx = CtxFondos {
        cfg: cfg.clone(),
        items: Rc::new(RefCell::new(Vec::new())),
        ruta_cfg: ruta_cfg.clone(),
        estado: estado.clone(),
        texto_buscar: Rc::new(RefCell::new(String::new())),
        coleccion: Rc::new(RefCell::new("*".to_string())),
        solo_favoritos: Rc::new(Cell::new(false)),
        on_extraer_paleta,
    };

    // Sub-pestañas estilo Wallpaper Engine
    let sub_stack = Stack::new();
    sub_stack.set_vexpand(true);
    sub_stack.set_hexpand(true);
    sub_stack.set_transition_type(gtk4::StackTransitionType::Crossfade);

    // ---- 1. Biblioteca ----
    let tab_bib = GBox::new(Orientation::Vertical, 10);
    let fila_busq = GBox::new(Orientation::Horizontal, 8);
    let search_bib = SearchEntry::new();
    search_bib.set_placeholder_text(Some(tr("wall.buscar_hint")));
    search_bib.set_hexpand(true);
    let dd_col = DropDown::from_strings(&[tr("wall.coleccion_todas")]);
    let colecciones_ids: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec!["*".to_string()]));
    let actualizando_cols = Rc::new(Cell::new(false));
    let cb_solo_fav = CheckButton::with_label(tr("wall.solo_favs"));
    fila_busq.append(&search_bib);
    fila_busq.append(&secundario(tr("wall.coleccion")));
    fila_busq.append(&dd_col);
    fila_busq.append(&cb_solo_fav);
    tab_bib.append(&fila_busq);

    let card_dirs = GBox::new(Orientation::Vertical, 8);
    card_dirs.add_css_class("gea-card");
    let fila_dir = GBox::new(Orientation::Horizontal, 8);
    let entry_dir = Entry::builder()
        .placeholder_text(tr("wall.carpeta_hint"))
        .hexpand(true)
        .build();
    let btn_add_dir = Button::with_label(tr("wall.anadir"));
    fila_dir.append(&entry_dir);
    fila_dir.append(&btn_add_dir);
    card_dirs.append(&fila_dir);
    let lista_dirs_box = GBox::new(Orientation::Vertical, 4);
    card_dirs.append(&lista_dirs_box);
    tab_bib.append(&card_dirs);

    let (grilla_bib, scroll_bib) = crear_grilla();
    tab_bib.append(&scroll_bib);

    // ---- 2. Animados ----
    let tab_anim = GBox::new(Orientation::Vertical, 10);
    tab_anim.append(&secundario(tr("wall.nota_capas")));
    let (grilla_anim, scroll_anim) = crear_grilla();
    tab_anim.append(&scroll_anim);

    // ---- 3. Imágenes ----
    let tab_img = GBox::new(Orientation::Vertical, 10);
    let fila_tr_img = GBox::new(Orientation::Horizontal, 8);
    let refs_tr: Vec<&str> = TRANSICIONES_VALIDAS.to_vec();
    let dd_tr_img = DropDown::from_strings(&refs_tr);
    if let Some(p) = TRANSICIONES_VALIDAS
        .iter()
        .position(|t| *t == ctx.cfg.borrow().transicion)
    {
        dd_tr_img.set_selected(p as u32);
    }
    fila_tr_img.append(&secundario(tr("wall.transicion")));
    fila_tr_img.append(&dd_tr_img);
    tab_img.append(&fila_tr_img);
    let (grilla_img, scroll_img) = crear_grilla();
    tab_img.append(&scroll_img);

    // ---- 4. Presentación ----
    let tab_pres = GBox::new(Orientation::Vertical, 12);
    let card_pres = GBox::new(Orientation::Vertical, 10);
    card_pres.add_css_class("gea-card");
    card_pres.append(&titulo_seccion(tr("wall.pres_titulo")));
    card_pres.append(&secundario(tr("wall.pres_desc")));

    let cb_pres_act = CheckButton::with_label(tr("wall.pres_activar"));
    cb_pres_act.set_active(ctx.cfg.borrow().presentacion_activa);
    let fila_int = GBox::new(Orientation::Horizontal, 8);
    let adj_int = Adjustment::new(
        ctx.cfg.borrow().presentacion_intervalo_min as f64,
        1.0,
        240.0,
        1.0,
        5.0,
        0.0,
    );
    let spin_int = SpinButton::new(Some(&adj_int), 1.0, 0);
    fila_int.append(&secundario(tr("wall.pres_intervalo")));
    fila_int.append(&spin_int);
    let cb_pres_rand = CheckButton::with_label(tr("wall.pres_aleatorio"));
    cb_pres_rand.set_active(ctx.cfg.borrow().presentacion_aleatorio);
    let cb_pres_fav = CheckButton::with_label(tr("wall.solo_favs"));
    cb_pres_fav.set_active(ctx.cfg.borrow().presentacion_solo_favoritos);
    let cb_pres_img = CheckButton::with_label(tr("wall.pres_solo_img"));
    cb_pres_img.set_active(ctx.cfg.borrow().presentacion_solo_imagenes);
    let btn_sig = Button::with_label(tr("wall.pres_siguiente"));
    btn_sig.add_css_class("suggested-action");

    card_pres.append(&cb_pres_act);
    card_pres.append(&fila_int);
    card_pres.append(&cb_pres_rand);
    card_pres.append(&cb_pres_fav);
    card_pres.append(&cb_pres_img);
    card_pres.append(&btn_sig);
    tab_pres.append(&card_pres);

    // ---- 5. Efectos y ajustes ----
    let tab_ef = GBox::new(Orientation::Vertical, 12);
    let card_ef = GBox::new(Orientation::Vertical, 10);
    card_ef.add_css_class("gea-card");
    card_ef.add_css_class("gea-panel");
    card_ef.append(&titulo_seccion(tr("wall.efectos_titulo")));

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
    if let Some(pos) = salidas.iter().position(|s| s == &ctx.cfg.borrow().monitor) {
        dd_mon.set_selected(pos as u32);
    }

    let dd_tr_ef = DropDown::from_strings(&refs_tr);
    if let Some(p) = TRANSICIONES_VALIDAS
        .iter()
        .position(|t| *t == ctx.cfg.borrow().transicion)
    {
        dd_tr_ef.set_selected(p as u32);
    }
    let adj_dur = Adjustment::new(
        ctx.cfg.borrow().transicion_duracion_ms as f64,
        100.0,
        3000.0,
        100.0,
        250.0,
        0.0,
    );
    let spin_dur = SpinButton::new(Some(&adj_dur), 100.0, 0);

    let ajustes_ids = ["llenar", "ajustar", "estirar"];
    let dd_fit = DropDown::from_strings(&[
        tr("wall.ajuste_llenar"),
        tr("wall.ajuste_ajustar"),
        tr("wall.ajuste_estirar"),
    ]);
    if let Some(p) = ajustes_ids
        .iter()
        .position(|a| *a == ctx.cfg.borrow().ajuste_video)
    {
        dd_fit.set_selected(p as u32);
    }

    let adj_fps = Adjustment::new(
        ctx.cfg.borrow().fps_limite as f64,
        10.0,
        60.0,
        5.0,
        10.0,
        0.0,
    );
    let spin_fps = SpinButton::new(Some(&adj_fps), 5.0, 0);

    let scale_brillo = Scale::with_range(Orientation::Horizontal, -50.0, 50.0, 5.0);
    scale_brillo.set_value(ctx.cfg.borrow().brillo as f64);
    scale_brillo.set_draw_value(true);
    scale_brillo.add_css_class("gea-slider");
    let scale_contraste = Scale::with_range(Orientation::Horizontal, -50.0, 50.0, 5.0);
    scale_contraste.set_value(ctx.cfg.borrow().contraste as f64);
    scale_contraste.set_draw_value(true);
    scale_contraste.add_css_class("gea-slider");
    let scale_sat = Scale::with_range(Orientation::Horizontal, -50.0, 50.0, 5.0);
    scale_sat.set_value(ctx.cfg.borrow().saturacion as f64);
    scale_sat.set_draw_value(true);
    scale_sat.add_css_class("gea-slider");

    let cb_mute = CheckButton::with_label(tr("wall.silenciar"));
    cb_mute.set_active(ctx.cfg.borrow().silenciar);
    let cb_loop = CheckButton::with_label(tr("wall.bucle"));
    cb_loop.set_active(ctx.cfg.borrow().bucle);
    let cb_pausa = CheckButton::with_label(tr("wall.auto_pausa"));
    cb_pausa.set_active(ctx.cfg.borrow().auto_pausa_juegos);

    let fila_m = GBox::new(Orientation::Horizontal, 10);
    fila_m.append(&secundario(tr("wall.monitor")));
    fila_m.append(&dd_mon);
    fila_m.append(&secundario(tr("wall.fps")));
    fila_m.append(&spin_fps);
    card_ef.append(&fila_m);

    let fila_t = GBox::new(Orientation::Horizontal, 10);
    fila_t.append(&secundario(tr("wall.transicion")));
    fila_t.append(&dd_tr_ef);
    fila_t.append(&secundario(tr("wall.transicion_dur")));
    fila_t.append(&spin_dur);
    card_ef.append(&fila_t);

    let fila_fit = GBox::new(Orientation::Horizontal, 10);
    fila_fit.append(&secundario(tr("wall.ajuste_video")));
    fila_fit.append(&dd_fit);
    card_ef.append(&fila_fit);

    card_ef.append(&secundario(tr("wall.brillo")));
    card_ef.append(&scale_brillo);
    card_ef.append(&secundario(tr("wall.contraste")));
    card_ef.append(&scale_contraste);
    card_ef.append(&secundario(tr("wall.saturacion")));
    card_ef.append(&scale_sat);

    let fila_chk = GBox::new(Orientation::Horizontal, 12);
    fila_chk.append(&cb_mute);
    fila_chk.append(&cb_loop);
    fila_chk.append(&cb_pausa);
    card_ef.append(&fila_chk);

    let btn_save_ef = Button::with_label(tr("wall.guardar_efectos"));
    btn_save_ef.add_css_class("suggested-action");
    card_ef.append(&btn_save_ef);
    card_ef.append(&secundario(tr("wall.nota_capas")));
    tab_ef.append(&card_ef);

    // ---- 6. Steam Workshop ----
    let tab_ws = GBox::new(Orientation::Vertical, 10);
    let card_ws = GBox::new(Orientation::Vertical, 6);
    card_ws.add_css_class("gea-card");
    card_ws.append(&titulo_seccion(tr("wall.workshop_titulo")));
    let tiene_we = motores.contains(&fondos::MotorFondo::LinuxWallpaperEngine);
    let msg_we = secundario(if tiene_we {
        tr("wall.workshop_ok")
    } else {
        tr("wall.workshop_falta")
    });
    card_ws.append(&msg_we);
    tab_ws.append(&card_ws);
    let (grilla_ws, scroll_ws) = crear_grilla();
    tab_ws.append(&scroll_ws);

    // ---- 7. Online (Wallhaven SFW) ----
    let tab_on = GBox::new(Orientation::Vertical, 10);
    let card_on = GBox::new(Orientation::Vertical, 8);
    card_on.add_css_class("gea-card");
    card_on.append(&titulo_seccion(tr("wall.online_titulo")));
    let fila_on = GBox::new(Orientation::Horizontal, 8);
    let entry_on = Entry::builder()
        .placeholder_text(tr("wall.online_hint"))
        .hexpand(true)
        .build();
    let btn_on_buscar = Button::with_label(tr("wall.online_buscar"));
    btn_on_buscar.add_css_class("suggested-action");
    fila_on.append(&entry_on);
    fila_on.append(&btn_on_buscar);
    card_on.append(&fila_on);

    let fila_tags = GBox::new(Orientation::Horizontal, 6);
    let mut btns_tags = Vec::new();
    for tag in ["cyberpunk", "minimal", "anime", "space", "nature", "dark"] {
        let bt = Button::with_label(tag);
        bt.add_css_class("gea-pill");
        fila_tags.append(&bt);
        btns_tags.push((tag, bt));
    }
    card_on.append(&fila_tags);
    card_on.append(&secundario(tr("wall.online_nota")));
    tab_on.append(&card_on);

    let (grilla_on, scroll_on) = crear_grilla();
    let vacio_on = secundario(tr("wall.online_vacio"));
    grilla_on.insert(&vacio_on, -1);
    tab_on.append(&scroll_on);

    // ---- 8. Crear (generador local PNG en Rust puro) ----
    let tab_crear = GBox::new(Orientation::Vertical, 12);
    let card_crear = GBox::new(Orientation::Vertical, 10);
    card_crear.add_css_class("gea-card");
    card_crear.append(&titulo_seccion(tr("wall.crear_titulo")));
    card_crear.append(&secundario(tr("wall.crear_desc")));

    let estilos_crear = [
        EstiloFondoGenerado::Degradado,
        EstiloFondoGenerado::Aurora,
        EstiloFondoGenerado::Cyberpunk,
        EstiloFondoGenerado::Grano,
    ];
    let dd_estilo = DropDown::from_strings(&[
        tr("wall.crear_estilo_degradado"),
        tr("wall.crear_estilo_aurora"),
        tr("wall.crear_estilo_cyberpunk"),
        tr("wall.crear_estilo_grano"),
    ]);
    let resoluciones = [(1920u32, 1080u32), (2560u32, 1440u32)];
    let dd_res = DropDown::from_strings(&["1920×1080", "2560×1440"]);

    let fila_er = GBox::new(Orientation::Horizontal, 10);
    fila_er.append(&secundario(tr("wall.crear_estilo")));
    fila_er.append(&dd_estilo);
    fila_er.append(&secundario(tr("wall.crear_resolucion")));
    fila_er.append(&dd_res);
    card_crear.append(&fila_er);

    let pal_init = fondos::paleta_actual_gea();
    let ent_c0 = Entry::builder()
        .text(fondos::rgb_a_hex(pal_init[0]))
        .width_chars(9)
        .build();
    let ent_c1 = Entry::builder()
        .text(fondos::rgb_a_hex(pal_init[1]))
        .width_chars(9)
        .build();
    let ent_c2 = Entry::builder()
        .text(fondos::rgb_a_hex(pal_init[2]))
        .width_chars(9)
        .build();
    let btn_usar_pal = Button::with_label(tr("wall.crear_usar_paleta"));
    let fila_cols = GBox::new(Orientation::Horizontal, 8);
    fila_cols.append(&secundario(tr("wall.crear_colores")));
    fila_cols.append(&ent_c0);
    fila_cols.append(&ent_c1);
    fila_cols.append(&ent_c2);
    fila_cols.append(&btn_usar_pal);
    card_crear.append(&fila_cols);

    let ent_nom_crear = Entry::builder()
        .placeholder_text(tr("wall.crear_nombre_hint"))
        .hexpand(true)
        .build();
    let fila_nom = GBox::new(Orientation::Horizontal, 8);
    fila_nom.append(&ent_nom_crear);
    card_crear.append(&fila_nom);

    let fila_acc_crear = GBox::new(Orientation::Horizontal, 8);
    let btn_gen = Button::with_label(tr("wall.crear_generar"));
    let btn_gen_ap = Button::with_label(tr("wall.crear_generar_aplicar"));
    btn_gen_ap.add_css_class("suggested-action");
    let btn_gen_pal = Button::with_label(tr("wall.extraer_paleta"));
    btn_gen_pal.set_sensitive(ctx.on_extraer_paleta.is_some());
    btn_gen_pal.set_visible(false);
    fila_acc_crear.append(&btn_gen);
    fila_acc_crear.append(&btn_gen_ap);
    fila_acc_crear.append(&btn_gen_pal);
    card_crear.append(&fila_acc_crear);
    tab_crear.append(&card_crear);

    let pic_creado = Picture::new();
    pic_creado.set_size_request(-1, 220);
    pic_creado.set_can_shrink(true);
    pic_creado.add_css_class("gea-preview-box");
    tab_crear.append(&pic_creado);
    let ultimo_creado: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));

    // Montar las 8 pestañas
    sub_stack.add_named(&tab_bib, Some("biblioteca"));
    sub_stack.add_named(&tab_anim, Some("animados"));
    sub_stack.add_named(&tab_img, Some("imagenes"));
    sub_stack.add_named(&tab_pres, Some("presentacion"));
    sub_stack.add_named(&tab_ef, Some("efectos"));
    sub_stack.add_named(&tab_ws, Some("workshop"));
    sub_stack.add_named(&tab_on, Some("online"));
    sub_stack.add_named(&tab_crear, Some("crear"));

    let pestanas = [
        ("biblioteca", tr("wall.tab_biblioteca")),
        ("animados", tr("wall.tab_animados")),
        ("imagenes", tr("wall.tab_imagenes")),
        ("presentacion", tr("wall.tab_presentacion")),
        ("efectos", tr("wall.tab_efectos")),
        ("workshop", tr("wall.tab_workshop")),
        ("online", tr("wall.tab_online")),
        ("crear", tr("wall.tab_crear")),
    ];
    let barra_pills = GBox::new(Orientation::Horizontal, 6);
    let mut btns_tabs = Vec::new();
    for (id, lbl) in pestanas {
        let b = Button::with_label(lbl);
        b.add_css_class("gea-pill");
        if id == "biblioteca" {
            b.add_css_class("suggested-action");
        }
        barra_pills.append(&b);
        btns_tabs.push((id, b));
    }
    let btns_tabs_rc = Rc::new(btns_tabs);
    for (id, b) in btns_tabs_rc.iter() {
        let id_sel = *id;
        let st = sub_stack.clone();
        let lista_b = btns_tabs_rc.clone();
        b.connect_clicked(move |_| {
            st.set_visible_child_name(id_sel);
            for (otro, ob) in lista_b.iter() {
                if *otro == id_sel {
                    ob.add_css_class("suggested-action");
                } else {
                    ob.remove_css_class("suggested-action");
                }
            }
        });
    }
    let barra_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .child(&barra_pills)
        .build();

    raiz.append(&barra_scroll);
    raiz.append(&sub_stack);

    // Repintar todas las grillas locales
    let repintar_slot: SlotFn = Rc::new(RefCell::new(None));
    let repintar_todo: Rc<dyn Fn()> = Rc::new({
        let slot = Rc::downgrade(&repintar_slot);
        let g_bib = grilla_bib.clone();
        let g_anim = grilla_anim.clone();
        let g_img = grilla_img.clone();
        let g_ws = grilla_ws.clone();
        let ctx_c = ctx.clone();
        move || {
            if let Some(s) = slot.upgrade() {
                if let Some(rep) = s.borrow().clone() {
                    poblar_grilla(&g_bib, FiltroGrilla::Biblioteca, &ctx_c, &rep);
                    poblar_grilla(&g_anim, FiltroGrilla::Animados, &ctx_c, &rep);
                    poblar_grilla(&g_img, FiltroGrilla::Imagenes, &ctx_c, &rep);
                    poblar_grilla(&g_ws, FiltroGrilla::Workshop, &ctx_c, &rep);
                }
            }
        }
    });
    *repintar_slot.borrow_mut() = Some(repintar_todo.clone());

    // Escaneo local
    let escanear: Rc<dyn Fn()> = Rc::new({
        let ctx_c = ctx.clone();
        let rep = repintar_todo.clone();
        let dd_col_c = dd_col.clone();
        let cols_ids = colecciones_ids.clone();
        let act_flag = actualizando_cols.clone();
        move || {
            let carpetas = carpetas_completas(&ctx_c.cfg.borrow());
            let ctx2 = ctx_c.clone();
            let rep2 = rep.clone();
            let dd_col2 = dd_col_c.clone();
            let cols_ids2 = cols_ids.clone();
            let act_flag2 = act_flag.clone();
            fondo_bg(
                move || fondos::escanear_fondos(&carpetas),
                move |res| {
                    let n = res.len();
                    let nuevas_cols = fondos::listar_colecciones(&res);
                    *ctx2.items.borrow_mut() = res;

                    // Actualizar lista de colecciones sin perder la selección si sigue existiendo.
                    let actual = ctx2.coleccion.borrow().clone();
                    let mut ids = vec!["*".to_string()];
                    let mut etiquetas = vec![tr("wall.coleccion_todas").to_string()];
                    for col in nuevas_cols {
                        etiquetas.push(col.clone());
                        ids.push(col);
                    }
                    let pos = ids.iter().position(|x| x == &actual).unwrap_or(0);
                    if pos == 0 {
                        *ctx2.coleccion.borrow_mut() = "*".to_string();
                    }
                    let refs: Vec<&str> = etiquetas.iter().map(String::as_str).collect();
                    act_flag2.set(true);
                    dd_col2.set_model(Some(&gtk4::StringList::new(&refs)));
                    dd_col2.set_selected(pos as u32);
                    act_flag2.set(false);
                    *cols_ids2.borrow_mut() = ids;

                    ctx2.estado
                        .set_label(&format!("{n} {}", tr("wall.detectados_fmt")));
                    rep2();
                },
            );
        }
    });

    // Chips de carpetas extra
    let dirs_slot: SlotFn = Rc::new(RefCell::new(None));
    let repintar_dirs: Rc<dyn Fn()> = Rc::new({
        let slot = Rc::downgrade(&dirs_slot);
        let box_dirs = lista_dirs_box.clone();
        let ctx_c = ctx.clone();
        let esc = escanear.clone();
        move || {
            while let Some(ch) = box_dirs.first_child() {
                box_dirs.remove(&ch);
            }
            let extra = ctx_c.cfg.borrow().carpetas_extra.clone();
            if extra.is_empty() {
                return;
            }
            box_dirs.append(&secundario(tr("wall.carpetas_extra")));
            for dir in extra {
                let row = GBox::new(Orientation::Horizontal, 8);
                let l = secundario(&dir.display().to_string());
                l.set_hexpand(true);
                let b_rm = Button::with_label(tr("wall.quitar"));
                let ctx2 = ctx_c.clone();
                let esc2 = esc.clone();
                let slot2 = slot.clone();
                let dir_c = dir.clone();
                b_rm.connect_clicked(move |_| {
                    {
                        let mut c = ctx2.cfg.borrow_mut();
                        c.carpetas_extra.retain(|x| x != &dir_c);
                        let _ = fondos::guardar_en(&ctx2.ruta_cfg, &c);
                    }
                    if let Some(s) = slot2.upgrade() {
                        if let Some(rd) = s.borrow().clone() {
                            rd();
                        }
                    }
                    esc2();
                });
                row.append(&l);
                row.append(&b_rm);
                box_dirs.append(&row);
            }
        }
    });
    *dirs_slot.borrow_mut() = Some(repintar_dirs.clone());

    // Avanzar presentación
    let avanzar_presentacion: Rc<dyn Fn()> = Rc::new({
        let ctx_c = ctx.clone();
        let rep = repintar_todo.clone();
        move || {
            let siguiente = {
                let items = ctx_c.items.borrow();
                let c = ctx_c.cfg.borrow();
                fondos::elegir_siguiente_fondo(&items, &c, semilla_actual()).cloned()
            };
            let Some(item) = siguiente else {
                ctx_c.estado.set_label(tr("wall.pres_sin_cand"));
                return;
            };
            let mut copia_cfg = ctx_c.cfg.borrow().clone();
            let ctx2 = ctx_c.clone();
            let rep2 = rep.clone();
            fondo_bg(
                move || {
                    let res = fondos::aplicar_fondo(&item, &mut copia_cfg);
                    (res, copia_cfg)
                },
                move |(res, nueva_cfg)| match res {
                    Ok(msg) => {
                        *ctx2.cfg.borrow_mut() = nueva_cfg;
                        let _ = fondos::guardar_en(&ctx2.ruta_cfg, &ctx2.cfg.borrow());
                        ctx2.estado.set_label(&msg);
                        rep2();
                    }
                    Err(e) => ctx2.estado.set_label(&e),
                },
            );
        }
    });

    // Búsqueda Online (Wallhaven SFW)
    let ejecutar_busqueda_online: Rc<dyn Fn(String)> = Rc::new({
        let grilla = grilla_on.clone();
        let ctx_c = ctx.clone();
        let esc = escanear.clone();
        let rep = repintar_todo.clone();
        move |consulta: String| {
            ctx_c.estado.set_label(tr("wall.online_buscando"));
            let grilla2 = grilla.clone();
            let ctx2 = ctx_c.clone();
            let esc2 = esc.clone();
            let rep2 = rep.clone();
            fondo_bg(
                move || fondos::buscar_wallhaven(&consulta, 1),
                move |res| {
                    while let Some(ch) = grilla2.first_child() {
                        grilla2.remove(&ch);
                    }
                    let lista: Vec<FondoOnline> = match res {
                        Ok(l) => l,
                        Err(e) => {
                            ctx2.estado.set_label(&e);
                            grilla2.insert(&secundario(&e), -1);
                            return;
                        }
                    };
                    ctx2.estado.set_label(&format!(
                        "{} {}",
                        lista.len(),
                        tr("wall.resultados_online")
                    ));
                    for f in lista.into_iter().take(18) {
                        let card = GBox::new(Orientation::Vertical, 6);
                        card.add_css_class("gea-card");
                        card.set_hexpand(true);
                        let pic = Picture::new();
                        pic.set_size_request(-1, 118);
                        pic.set_can_shrink(true);
                        pic.add_css_class("gea-preview-box");
                        card.append(&pic);

                        let id_t = f.id.clone();
                        let url_t = f.url_miniatura.clone();
                        let pic_c = pic.clone();
                        fondo_bg(
                            move || descargar_thumb_si_falta(&id_t, &url_t),
                            move |opt| {
                                if let Some(p) = opt {
                                    pic_c.set_filename(Some(&p));
                                }
                            },
                        );

                        let nom = texto(&format!("Wallhaven {}", f.id));
                        nom.add_css_class("gea-card-title");
                        card.append(&nom);
                        let mb = (f.tamano_bytes as f64) / (1024.0 * 1024.0);
                        card.append(&secundario(&format!(
                            "{} · {:.1} MB · {}",
                            f.resolucion, mb, f.categoria
                        )));

                        let btn_dl = Button::with_label(tr("wall.online_descargar"));
                        btn_dl.add_css_class("suggested-action");
                        let f_dl = f.clone();
                        let ctx3 = ctx2.clone();
                        let esc3 = esc2.clone();
                        let rep3 = rep2.clone();
                        btn_dl.connect_clicked(move |b| {
                            b.set_sensitive(false);
                            let mut copia_cfg = ctx3.cfg.borrow().clone();
                            let f_bg = f_dl.clone();
                            let dest_dir = fondos::carpeta_descargas_online();
                            let b2 = b.clone();
                            let ctx4 = ctx3.clone();
                            let esc4 = esc3.clone();
                            let rep4 = rep3.clone();
                            fondo_bg(
                                move || {
                                    let item = fondos::descargar_fondo_online(&f_bg, &dest_dir)?;
                                    let msg = fondos::aplicar_fondo(&item, &mut copia_cfg)?;
                                    Ok::<_, String>((msg, copia_cfg))
                                },
                                move |res| {
                                    b2.set_sensitive(true);
                                    match res {
                                        Ok((msg, nueva_cfg)) => {
                                            *ctx4.cfg.borrow_mut() = nueva_cfg;
                                            let _ = fondos::guardar_en(
                                                &ctx4.ruta_cfg,
                                                &ctx4.cfg.borrow(),
                                            );
                                            ctx4.estado.set_label(&msg);
                                            esc4();
                                            rep4();
                                        }
                                        Err(e) => ctx4.estado.set_label(&e),
                                    }
                                },
                            );
                        });
                        card.append(&btn_dl);
                        grilla2.insert(&card, -1);
                    }
                },
            );
        }
    });

    // Conexiones de controles
    {
        let ctx_c = ctx.clone();
        let cols_ids = colecciones_ids.clone();
        let act_flag = actualizando_cols.clone();
        let rep = repintar_todo.clone();
        dd_col.connect_selected_notify(move |dd| {
            if act_flag.get() {
                return;
            }
            let sel = cols_ids
                .borrow()
                .get(dd.selected() as usize)
                .cloned()
                .unwrap_or_else(|| "*".to_string());
            *ctx_c.coleccion.borrow_mut() = sel;
            rep();
        });
    }
    {
        let c0 = ent_c0.clone();
        let c1 = ent_c1.clone();
        let c2 = ent_c2.clone();
        btn_usar_pal.connect_clicked(move |_| {
            let pal = fondos::paleta_actual_gea();
            c0.set_text(&fondos::rgb_a_hex(pal[0]));
            c1.set_text(&fondos::rgb_a_hex(pal[1]));
            c2.set_text(&fondos::rgb_a_hex(pal[2]));
        });
    }
    {
        let lanzar_crear = {
            let ctx_c = ctx.clone();
            let dd_est = dd_estilo.clone();
            let dd_r = dd_res.clone();
            let e0 = ent_c0.clone();
            let e1 = ent_c1.clone();
            let e2 = ent_c2.clone();
            let e_nom = ent_nom_crear.clone();
            let pic_c = pic_creado.clone();
            let ult = ultimo_creado.clone();
            let b_pal = btn_gen_pal.clone();
            let esc = escanear.clone();
            let rep = repintar_todo.clone();
            Rc::new(move |btn: &Button, aplicar_al_terminar: bool| {
                let (Some(c0), Some(c1), Some(c2)) = (
                    fondos::parsear_hex_rgb(&e0.text()),
                    fondos::parsear_hex_rgb(&e1.text()),
                    fondos::parsear_hex_rgb(&e2.text()),
                ) else {
                    ctx_c.estado.set_label(tr("wall.crear_color_invalido"));
                    return;
                };
                let estilo = estilos_crear
                    .get(dd_est.selected() as usize)
                    .copied()
                    .unwrap_or(EstiloFondoGenerado::Degradado);
                let (ancho, alto) = resoluciones
                    .get(dd_r.selected() as usize)
                    .copied()
                    .unwrap_or((1920, 1080));
                let params = ParamsGenerarFondo {
                    estilo,
                    ancho,
                    alto,
                    colores: [c0, c1, c2],
                    nombre: e_nom.text().to_string(),
                    semilla: semilla_actual(),
                };
                let dest = fondos::carpeta_creados();
                let mut copia_cfg = ctx_c.cfg.borrow().clone();
                btn.set_sensitive(false);
                ctx_c.estado.set_label(tr("wall.crear_generando"));
                let b2 = btn.clone();
                let ctx2 = ctx_c.clone();
                let pic2 = pic_c.clone();
                let ult2 = ult.clone();
                let b_pal2 = b_pal.clone();
                let esc2 = esc.clone();
                let rep2 = rep.clone();
                fondo_bg(
                    move || {
                        let item = fondos::crear_y_guardar_fondo(&params, &dest)?;
                        let msg = if aplicar_al_terminar {
                            fondos::aplicar_fondo(&item, &mut copia_cfg)?
                        } else {
                            tr("wall.crear_guardado").to_string()
                        };
                        Ok::<_, String>((item, msg, copia_cfg))
                    },
                    move |res| {
                        b2.set_sensitive(true);
                        match res {
                            Ok((item, msg, nueva_cfg)) => {
                                pic2.set_filename(Some(&item.ruta));
                                *ult2.borrow_mut() = Some(item.ruta);
                                if ctx2.on_extraer_paleta.is_some() {
                                    b_pal2.set_visible(true);
                                }
                                if aplicar_al_terminar {
                                    *ctx2.cfg.borrow_mut() = nueva_cfg;
                                    let _ = fondos::guardar_en(&ctx2.ruta_cfg, &ctx2.cfg.borrow());
                                }
                                ctx2.estado.set_label(&msg);
                                esc2();
                                rep2();
                            }
                            Err(e) => ctx2.estado.set_label(&e),
                        }
                    },
                );
            })
        };
        let l1 = lanzar_crear.clone();
        btn_gen.connect_clicked(move |b| l1(b, false));
        let l2 = lanzar_crear;
        btn_gen_ap.connect_clicked(move |b| l2(b, true));
        if let Some(cb_pal) = ctx.on_extraer_paleta.clone() {
            let ult = ultimo_creado.clone();
            btn_gen_pal.connect_clicked(move |_| {
                if let Some(p) = ult.borrow().clone() {
                    cb_pal(p);
                }
            });
        }
    }
    {
        let ctx_c = ctx.clone();
        let rep = repintar_todo.clone();
        search_bib.connect_search_changed(move |se| {
            *ctx_c.texto_buscar.borrow_mut() = se.text().to_string();
            rep();
        });
    }
    {
        let ctx_c = ctx.clone();
        let rep = repintar_todo.clone();
        cb_solo_fav.connect_toggled(move |cb| {
            ctx_c.solo_favoritos.set(cb.is_active());
            rep();
        });
    }
    {
        let ctx_c = ctx.clone();
        let dd_ef = dd_tr_ef.clone();
        dd_tr_img.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if let Some(t) = TRANSICIONES_VALIDAS.get(idx) {
                let mut c = ctx_c.cfg.borrow_mut();
                c.transicion = (*t).to_string();
                let _ = fondos::guardar_en(&ctx_c.ruta_cfg, &c);
            }
            if dd_ef.selected() != dd.selected() {
                dd_ef.set_selected(dd.selected());
            }
        });
    }
    {
        let ctx_c = ctx.clone();
        let esc = escanear.clone();
        let rep_d = repintar_dirs.clone();
        btn_add_dir.connect_clicked(move |_| {
            let txt = entry_dir.text().trim().to_string();
            let p = PathBuf::from(&txt);
            if txt.is_empty() || !p.is_absolute() || !p.is_dir() {
                ctx_c.estado.set_label(tr("wall.carpeta_invalida"));
                return;
            }
            {
                let mut c = ctx_c.cfg.borrow_mut();
                if !c.carpetas_extra.iter().any(|x| x == &p) {
                    c.carpetas_extra.push(p);
                }
                let _ = fondos::guardar_en(&ctx_c.ruta_cfg, &c);
            }
            entry_dir.set_text("");
            rep_d();
            esc();
        });
    }
    {
        let e = escanear.clone();
        btn_recargar.connect_clicked(move |_| e());
    }
    {
        let ctx_c = ctx.clone();
        let rep = repintar_todo.clone();
        btn_detener.connect_clicked(move |b| {
            b.set_sensitive(false);
            let mut copia = ctx_c.cfg.borrow().clone();
            let b2 = b.clone();
            let ctx2 = ctx_c.clone();
            let rep2 = rep.clone();
            fondo_bg(
                move || {
                    let r = fondos::restaurar_anterior(&mut copia);
                    (r, copia)
                },
                move |(r, nueva_cfg)| {
                    b2.set_sensitive(true);
                    match r {
                        Ok(msg) => {
                            *ctx2.cfg.borrow_mut() = nueva_cfg;
                            let _ = fondos::guardar_en(&ctx2.ruta_cfg, &ctx2.cfg.borrow());
                            ctx2.estado.set_label(&msg);
                            rep2();
                        }
                        Err(e) => ctx2.estado.set_label(&e),
                    }
                },
            );
        });
    }
    {
        let av = avanzar_presentacion.clone();
        btn_sig.connect_clicked(move |_| av());
    }
    {
        let ctx_c = ctx.clone();
        let guardar_pres = {
            let ctx_c = ctx_c.clone();
            let cb_act = cb_pres_act.clone();
            let sp_int = spin_int.clone();
            let cb_rand = cb_pres_rand.clone();
            let cb_fav = cb_pres_fav.clone();
            let cb_img = cb_pres_img.clone();
            Rc::new(move || {
                let mut c = ctx_c.cfg.borrow_mut();
                c.presentacion_activa = cb_act.is_active();
                c.presentacion_intervalo_min = sp_int.value().round().clamp(1.0, 240.0) as u32;
                c.presentacion_aleatorio = cb_rand.is_active();
                c.presentacion_solo_favoritos = cb_fav.is_active();
                c.presentacion_solo_imagenes = cb_img.is_active();
                let _ = fondos::guardar_en(&ctx_c.ruta_cfg, &c);
            })
        };
        let g1 = guardar_pres.clone();
        cb_pres_act.connect_toggled(move |_| g1());
        let g2 = guardar_pres.clone();
        spin_int.connect_value_changed(move |_| g2());
        let g3 = guardar_pres.clone();
        cb_pres_rand.connect_toggled(move |_| g3());
        let g4 = guardar_pres.clone();
        cb_pres_fav.connect_toggled(move |_| g4());
        let g5 = guardar_pres.clone();
        cb_pres_img.connect_toggled(move |_| g5());
    }
    {
        let ctx_c = ctx.clone();
        let salidas = salidas.clone();
        let dd_img = dd_tr_img.clone();
        btn_save_ef.connect_clicked(move |_| {
            {
                let mut c = ctx_c.cfg.borrow_mut();
                c.monitor = salidas
                    .get(dd_mon.selected() as usize)
                    .cloned()
                    .unwrap_or_else(|| "*".into());
                c.transicion = TRANSICIONES_VALIDAS
                    .get(dd_tr_ef.selected() as usize)
                    .copied()
                    .unwrap_or("fade")
                    .to_string();
                c.transicion_duracion_ms = spin_dur.value().round().clamp(100.0, 3000.0) as u32;
                c.ajuste_video = ajustes_ids
                    .get(dd_fit.selected() as usize)
                    .copied()
                    .unwrap_or("llenar")
                    .to_string();
                c.fps_limite = spin_fps.value().round().clamp(10.0, 60.0) as u32;
                c.brillo = scale_brillo.value().round().clamp(-50.0, 50.0) as i32;
                c.contraste = scale_contraste.value().round().clamp(-50.0, 50.0) as i32;
                c.saturacion = scale_sat.value().round().clamp(-50.0, 50.0) as i32;
                c.silenciar = cb_mute.is_active();
                c.bucle = cb_loop.is_active();
                c.auto_pausa_juegos = cb_pausa.is_active();
                let _ = fondos::guardar_en(&ctx_c.ruta_cfg, &c);
            }
            if dd_img.selected() != dd_tr_ef.selected() {
                dd_img.set_selected(dd_tr_ef.selected());
            }
            ctx_c.estado.set_label(tr("wall.guardado_ok"));
        });
    }
    {
        let busq = ejecutar_busqueda_online.clone();
        let ent = entry_on.clone();
        btn_on_buscar.connect_clicked(move |_| busq(ent.text().to_string()));
        let busq2 = ejecutar_busqueda_online.clone();
        entry_on.connect_activate(move |e| busq2(e.text().to_string()));
        for (tag, bt) in btns_tags {
            let busq3 = ejecutar_busqueda_online.clone();
            let ent3 = entry_on.clone();
            bt.connect_clicked(move |_| {
                ent3.set_text(tag);
                busq3(tag.to_string());
            });
        }
    }

    // Temporizador ligero de presentación automática (se detiene al destruirse el panel)
    {
        let weak_raiz = raiz.downgrade();
        let ctx_t = ctx.clone();
        let av_t = avanzar_presentacion.clone();
        let ultima = Rc::new(Cell::new(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        ));
        glib::timeout_add_seconds_local(30, move || {
            if weak_raiz.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            let (activa, intervalo_s, pausa_juego) = {
                let c = ctx_t.cfg.borrow();
                (
                    c.presentacion_activa,
                    (c.presentacion_intervalo_min.clamp(1, 240) as u64) * 60,
                    c.auto_pausa_juegos,
                )
            };
            if !activa || (pausa_juego && juego::hay_juego()) {
                return glib::ControlFlow::Continue;
            }
            let ahora = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if ahora.saturating_sub(ultima.get()) >= intervalo_s {
                ultima.set(ahora);
                av_t();
            }
            glib::ControlFlow::Continue
        });
    }

    repintar_dirs();
    escanear();
    // Los repintados solo guardan referencias débiles a estos huecos: viven lo que el panel.
    raiz.connect_destroy(move |_| {
        repintar_slot.borrow_mut().take();
        dirs_slot.borrow_mut().take();
    });
    raiz
}
