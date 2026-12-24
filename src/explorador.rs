//! Catálogo local persistente de personalización. Consulta APIs públicas de varios proveedores;
//! no descarga ni ejecuta contenido al buscar. Las búsquedas se reparten entre categorías.
use crate::{
    descubrir::Candidato,
    proveedores::{self, Fuente, FUENTES},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const CATEGORIAS: &[(&str, &str, &str)] = &[
    ("hyprland", "Dotfiles · Hyprland", "hyprland dotfiles"),
    ("niri", "Dotfiles · Niri", "niri dotfiles"),
    ("sway", "Dotfiles · Sway", "sway dotfiles"),
    (
        "wayland",
        "Compositores y escritorios",
        "wayland desktop shell dotfiles",
    ),
    ("x11", "Dotfiles · i3 y X11", "i3 linux dotfiles"),
    ("kde", "KDE Plasma", "kde plasma customization"),
    ("gnome", "GNOME", "gnome shell extension"),
    ("dolphin", "Dolphin · KDE", "dolphin kde service menu"),
    (
        "thunar",
        "Thunar · Gestor de archivos",
        "thunar custom actions",
    ),
    ("nautilus", "Nautilus · GNOME Files", "nautilus extension"),
    (
        "nemo",
        "Nemo · Gestor de archivos",
        "nemo file manager actions",
    ),
    ("konsole", "Konsole · Temas", "konsole color scheme"),
    ("kitty", "Kitty · Temas", "kitty terminal themes"),
    ("ghostty", "Ghostty · Temas", "ghostty themes"),
    ("noctalia", "Noctalia · Shell", "noctalia shell dotfiles"),
    ("shells", "Shells", "quickshell wayland shell"),
    ("widgets", "Widgets y paneles", "linux desktop widgets"),
    ("temas", "Temas GTK", "gtk theme"),
    ("qt", "Temas Qt", "qt linux theme"),
    ("iconos", "Iconos", "linux icon theme"),
    ("cursores", "Cursores", "linux cursor theme"),
    ("docks", "Docks y barras", "linux wayland dock"),
    ("lanzadores", "Lanzadores", "wayland application launcher"),
    ("fondos", "Fondos de pantalla", "linux wallpapers"),
    ("bloqueo", "Bloqueo de pantalla", "wayland lockscreen theme"),
    ("inicio", "Pantallas de entrada", "sddm theme"),
    (
        "terminal",
        "Terminales y configuración",
        "terminal shell prompt dotfiles",
    ),
    ("fuentes", "Fuentes", "linux fonts"),
    ("mascotas", "Mascotas y personajes", "linux desktop pet"),
    ("ia", "Asistentes y chats IA", "linux desktop gemini chat"),
    ("animaciones", "Fondos animados", "linux animated wallpaper"),
    ("notificaciones", "Notificaciones", "wayland notifications"),
    ("audio", "Visualizadores de audio", "linux audio visualizer"),
    (
        "extensiones",
        "Extensiones de escritorio",
        "linux desktop extensions",
    ),
    (
        "efectos",
        "Efectos de ventanas",
        "linux desktop window effects",
    ),
    (
        "gestores",
        "Gestores de archivos",
        "linux file manager theme",
    ),
    ("navegadores", "Temas de navegador", "firefox theme"),
    ("conky", "Monitores Conky", "conky themes"),
    ("plymouth", "Arranque animado", "plymouth themes"),
    ("grub", "Temas de GRUB", "grub themes"),
    (
        "automatizacion",
        "Automatización",
        "linux desktop dotfiles automation",
    ),
    ("barras", "Barras y estado", "waybar themes"),
    (
        "calendarios",
        "Calendarios y relojes",
        "linux desktop calendar widget",
    ),
    (
        "productividad",
        "Productividad",
        "linux desktop productivity widget",
    ),
    (
        "accesibilidad",
        "Accesibilidad",
        "linux desktop accessibility",
    ),
    ("otros", "Otros complementos", "linux desktop customization"),
    (
        "inspiracion",
        "Inspiración de la comunidad",
        "linux desktop customization",
    ),
];
// Mezcla tipos en las primeras barridas; no dedica una barrida completa a un solo compositor.
const ORDEN_BARRIDA: &[&str] = &[
    "hyprland",
    "shells",
    "temas",
    "widgets",
    "iconos",
    "fondos",
    "niri",
    "cursores",
    "docks",
    "lanzadores",
    "qt",
    "bloqueo",
    "sway",
    "kde",
    "gnome",
    "x11",
    "wayland",
    "inicio",
    "terminal",
    "fuentes",
    "mascotas",
    "ia",
    "animaciones",
    "notificaciones",
    "audio",
    "extensiones",
    "efectos",
    "gestores",
    "dolphin",
    "thunar",
    "nautilus",
    "nemo",
    "konsole",
    "kitty",
    "ghostty",
    "noctalia",
    "navegadores",
    "conky",
    "plymouth",
    "grub",
    "automatizacion",
    "barras",
    "calendarios",
    "productividad",
    "accesibilidad",
    "otros",
    "inspiracion",
];
const POR_BARRIDA: usize = 6;
const MAX_ENTRADAS: usize = 6000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ficha {
    pub candidato: Candidato,
    pub categorias: Vec<String>,
    #[serde(default)]
    pub ultima_vez: u64,
}

/// Corrige etiquetas de categoría cuando una tienda/búsqueda devolvió un tema, cursor, icono,
/// widget o fondo bajo una consulta amplia (p. ej. `Dotfiles · Hyprland`).
pub fn etiqueta_categoria_real(f: &Ficha) -> String {
    let texto = format!(
        "{} {}",
        f.candidato.nombre_completo, f.candidato.descripcion
    )
    .to_lowercase();
    let inferida = if texto.contains("cursor theme")
        || texto.contains("cursor")
        || texto.contains("xcursor")
        || texto.contains("hyprcursor")
    {
        Some("cursores")
    } else if texto.contains("icon theme")
        || texto.contains("icons pack")
        || texto.contains("iconos")
    {
        Some("iconos")
    } else if texto.contains("wallpaper")
        || texto.contains("fondo de pantalla")
        || texto.contains("fondos")
    {
        Some("fondos")
    } else if texto.contains("gtk theme")
        || texto.contains("gtk-theme")
        || texto.contains("gtk4 theme")
    {
        Some("temas")
    } else if texto.contains("waybar") || texto.contains("polybar") || texto.contains("dock") {
        Some("docks")
    } else if texto.contains("widget")
        || texto.contains("plasmoid")
        || texto.contains("conky")
        || texto.contains("eww")
    {
        Some("widgets")
    } else {
        None
    };

    if let Some(id) = inferida {
        if let Some((_, nombre, _)) = CATEGORIAS.iter().find(|(k, _, _)| *k == id) {
            return (*nombre).to_string();
        }
    }
    let labels: Vec<&str> = f
        .categorias
        .iter()
        .filter_map(|k| {
            CATEGORIAS
                .iter()
                .find(|(id, _, _)| id == k)
                .map(|(_, n, _)| *n)
        })
        .collect();
    if labels.is_empty() {
        "Otros".to_string()
    } else {
        labels.join(" · ")
    }
}

/// Clasificación rápida para filtros de la portada de Catálogo.
pub fn es_widget_o_complemento(f: &Ficha) -> bool {
    let texto = format!(
        "{} {}",
        f.candidato.nombre_completo, f.candidato.descripcion
    )
    .to_lowercase();
    let cats = f.categorias.iter().map(String::as_str);
    cats.clone().any(|c| {
        matches!(
            c,
            "widgets"
                | "docks"
                | "barras"
                | "temas"
                | "qt"
                | "iconos"
                | "cursores"
                | "fondos"
                | "conky"
                | "extensiones"
        )
    }) || texto.contains("widget")
        || texto.contains("cursor")
        || texto.contains("icon theme")
        || texto.contains("wallpaper")
        || texto.contains("waybar")
        || texto.contains("dock")
}
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Explorador {
    pub fichas: BTreeMap<String, Ficha>,
    paginas: BTreeMap<String, u32>,
    siguiente: usize,
    pub ultima_barrida: u64,
    #[serde(default)]
    cursores_fuentes: BTreeMap<String, usize>,
    #[serde(default)]
    pausa_fuentes: BTreeMap<String, u64>,
    #[serde(default)]
    siguiente_fuente: usize,
}
#[derive(Debug, Default)]
pub struct Resumen {
    pub nuevos: usize,
    pub consultadas: usize,
    pub aviso: Option<String>,
}
fn segundos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn ruta() -> PathBuf {
    crate::biblioteca::ruta_datos().with_file_name("explorador.json")
}
pub fn cargar(p: &Path) -> Result<Explorador, String> {
    if !p.exists() {
        return Ok(Explorador::default());
    }
    serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Catálogo ilegible: {e}"))
}
pub fn guardar(p: &Path, e: &Explorador) -> Result<(), String> {
    crate::biblioteca::guardar_json(p, e)
}
static ACTUALIZACION: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub fn actualizar(categoria: Option<&str>, fuente: Option<Fuente>) -> Result<Resumen, String> {
    let _g = ACTUALIZACION
        .try_lock()
        .map_err(|_| "Ya hay una barrida en curso")?;
    let p = ruta();
    let mut e = cargar(&p)?;
    let r = e.barrer_fuentes(categoria, fuente, crate::descubrir::solicitar);
    guardar(&p, &e)?;
    Ok(r)
}
pub fn buscar_texto(
    q: &str,
    categoria: Option<&str>,
    fuente: Option<Fuente>,
) -> Result<Resumen, String> {
    let _g = ACTUALIZACION
        .try_lock()
        .map_err(|_| "Ya hay una barrida en curso")?;
    let p = ruta();
    let mut e = cargar(&p)?;
    let r = e.barrer_texto(q, categoria, fuente, crate::descubrir::solicitar)?;
    guardar(&p, &e)?;
    Ok(r)
}
pub fn importar_archivo(archivo: &Path) -> Result<usize, String> {
    let _g = ACTUALIZACION
        .try_lock()
        .map_err(|_| "Espera a que termine la barrida")?;
    let m = fs::symlink_metadata(archivo).map_err(|e| e.to_string())?;
    if !m.is_file() || m.len() > 2 * 1024 * 1024 {
        return Err("Archivo de catálogo inválido".into());
    }
    let j = fs::read_to_string(archivo).map_err(|e| e.to_string())?;
    let p = ruta();
    let mut e = cargar(&p)?;
    let n = e.incorporar_catalogo(&j)?;
    guardar(&p, &e)?;
    Ok(n)
}
impl Explorador {
    pub fn requiere_actualizacion(&self) -> bool {
        segundos().saturating_sub(self.ultima_barrida) >= 6 * 3600
    }
    pub fn incorporar(&mut self, c: Candidato, categorias: Vec<String>) -> bool {
        let Some(id) = crate::origen::identidad_enlace(&c.url) else {
            return false;
        };
        let c = proveedores::acotar(c);
        if let Some(f) = self.fichas.get_mut(&id) {
            for k in categorias {
                if !f.categorias.contains(&k) {
                    f.categorias.push(k);
                }
            }
            // No borra una licencia ya declarada cuando otra fuente no informa de ella.
            if c.licencia.is_some() || f.candidato.licencia.is_none() {
                f.candidato = c;
            }
            f.ultima_vez = segundos();
            false
        } else {
            // Solo se renueva la caché; los favoritos y descargas están en Mi biblioteca.
            if self.fichas.len() >= MAX_ENTRADAS {
                if let Some(viejo) = self
                    .fichas
                    .iter()
                    .min_by_key(|(_, f)| f.ultima_vez)
                    .map(|(k, _)| k.clone())
                {
                    self.fichas.remove(&viejo);
                }
            }
            self.fichas.insert(
                id,
                Ficha {
                    candidato: c,
                    categorias,
                    ultima_vez: segundos(),
                },
            );
            true
        }
    }
    pub fn incorporar_catalogo(&mut self, json: &str) -> Result<usize, String> {
        let entradas = proveedores::importar_catalogo(json)?;
        Ok(entradas
            .into_iter()
            .map(|(c, cat)| self.incorporar(c, cat) as usize)
            .sum())
    }
    pub fn barrer_texto<F>(
        &mut self,
        q: &str,
        categoria: Option<&str>,
        fuente: Option<Fuente>,
        mut consultar: F,
    ) -> Result<Resumen, String>
    where
        F: FnMut(&proveedores::Peticion) -> Result<String, String>,
    {
        let q = q.trim().to_lowercase();
        if q.is_empty()
            || q.chars().count() > 80
            || q.chars()
                .any(|c| !(c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')))
        {
            return Err(
                "Busca con letras, números, espacios o guiones (máximo 80 caracteres)".into(),
            );
        }
        let clave = categoria
            .or_else(|| {
                CATEGORIAS
                    .iter()
                    .find(|(k, _, _)| *k == q)
                    .map(|(k, _, _)| *k)
            })
            .unwrap_or("otros");
        if !CATEGORIAS.iter().any(|(k, _, _)| *k == clave) {
            return Err("Categoría desconocida".into());
        }
        let mut r = Resumen::default();
        if self.ultima_barrida != 0 && segundos().saturating_sub(self.ultima_barrida) < 60 {
            r.aviso = Some("Espera 60 segundos entre barridas.".into());
            return Ok(r);
        }
        self.ultima_barrida = segundos();
        let mut errores = vec![];
        for f in FUENTES
            .iter()
            .copied()
            .filter(|f| *f != Fuente::Lemmy && fuente.is_none_or(|x| x == *f))
        {
            if self
                .pausa_fuentes
                .get(f.id())
                .is_some_and(|t| *t > segundos())
            {
                errores.push(format!("{}: pausa por límite", f.nombre()));
                continue;
            }
            let key = format!("texto:{}:{:016x}", f.id(), crate::idioma::fnv1a(&q));
            let pagina = self.paginas.get(&key).copied().unwrap_or(1);
            let pet = f.peticion_texto(&q, pagina);
            match consultar(&pet).and_then(|s| f.parsear(&s)) {
                Ok(v) => {
                    r.consultadas += 1;
                    for c in v {
                        let t = format!("{} {}", c.nombre_completo, c.descripcion).to_lowercase();
                        if q.split_whitespace().all(|w| t.contains(w))
                            && proveedores::coincide_categoria(&c, clave)
                        {
                            r.nuevos += self.incorporar(c, vec![clave.into()]) as usize;
                        }
                    }
                    if self.paginas.len() < 3000 || self.paginas.contains_key(&key) {
                        self.paginas.insert(
                            key,
                            if pagina >= 10 || !f.paginada() {
                                1
                            } else {
                                pagina + 1
                            },
                        );
                    }
                }
                Err(e) => {
                    if e.contains("429") || e.contains("403") {
                        self.pausa_fuentes
                            .insert(f.id().into(), segundos() + 15 * 60);
                    }
                    errores.push(format!(
                        "{}: {}",
                        f.nombre(),
                        e.chars().take(100).collect::<String>()
                    ));
                }
            }
        }
        if !errores.is_empty() {
            r.aviso = Some(errores.join(" · "));
        }
        Ok(r)
    }
    pub fn barrer<F>(&mut self, categoria: Option<&str>, consultar: F) -> Resumen
    where
        F: FnMut(&str) -> Result<String, String>,
    {
        let mut consultar = consultar;
        self.barrer_fuentes(categoria, Some(Fuente::GitHub), |p| consultar(&p.url))
    }
    pub fn barrer_fuentes<F>(
        &mut self,
        categoria: Option<&str>,
        fuente: Option<Fuente>,
        mut consultar: F,
    ) -> Resumen
    where
        F: FnMut(&proveedores::Peticion) -> Result<String, String>,
    {
        let mut r = Resumen::default();
        if self.ultima_barrida != 0 && segundos().saturating_sub(self.ultima_barrida) < 60 {
            r.aviso = Some("Espera 60 segundos entre barridas.".into());
            return r;
        }
        if categoria.is_some_and(|k| !CATEGORIAS.iter().any(|(id, _, _)| *id == k)) {
            r.aviso = Some("Categoría desconocida".into());
            return r;
        }
        // Selección general: seis solicitudes totales, repartidas. Una categoría seleccionada
        // busca una vez en cada proveedor. El cursor por fuente evita repetir la misma categoría.
        let fuentes: Vec<Fuente> = match (fuente, categoria) {
            (Some(f), Some(k)) if !f.acepta(k) => {
                r.aviso = Some(format!("{} no consulta esa categoría", f.nombre()));
                return r;
            }
            (Some(f), Some(_)) => vec![f],
            (Some(f), None) => vec![f; if f == Fuente::Lemmy { 1 } else { POR_BARRIDA }],
            (None, Some(k)) => FUENTES.iter().copied().filter(|f| f.acepta(k)).collect(),
            (None, None) => {
                let v = (0..POR_BARRIDA)
                    .map(|i| FUENTES[(self.siguiente_fuente + i) % FUENTES.len()])
                    .collect();
                self.siguiente_fuente = (self.siguiente_fuente + POR_BARRIDA) % FUENTES.len();
                v
            }
        };
        self.ultima_barrida = segundos();
        let mut errores = Vec::new();
        let mut fallidas = Vec::new();
        for f in fuentes {
            if fallidas.contains(&f) {
                continue;
            }
            if self
                .pausa_fuentes
                .get(f.id())
                .is_some_and(|t| *t > segundos())
            {
                errores.push(format!("{}: pausa por límite de peticiones", f.nombre()));
                fallidas.push(f);
                continue;
            }
            let cursor = if f == Fuente::GitHub {
                self.siguiente
            } else {
                *self.cursores_fuentes.get(f.id()).unwrap_or(&0)
            };
            let cursor = (0..ORDEN_BARRIDA.len())
                .map(|i| (cursor + i) % ORDEN_BARRIDA.len())
                .find(|i| f.acepta(ORDEN_BARRIDA[*i]))
                .unwrap_or(0);
            let k = categoria.unwrap_or(ORDEN_BARRIDA[cursor]);
            let (_, _, consulta) = CATEGORIAS.iter().find(|(id, _, _)| *id == k).unwrap();
            let clave = if f == Fuente::GitHub {
                k.to_owned()
            } else {
                format!("{}:{k}", f.id())
            };
            let pagina = self.paginas.get(&clave).copied().unwrap_or(1);
            let peticion = f.peticion(consulta, k, pagina);
            match consultar(&peticion).and_then(|s| f.parsear(&s)) {
                Ok(resultados) => {
                    r.consultadas += 1;
                    for c in resultados {
                        if !proveedores::coincide_categoria(&c, k) {
                            continue;
                        }
                        r.nuevos += self.incorporar(c, vec![k.into()]) as usize;
                    }
                    self.paginas.insert(
                        clave,
                        if pagina >= 10 || !f.paginada() {
                            1
                        } else {
                            pagina + 1
                        },
                    );
                    if categoria.is_none() {
                        let siguiente = (cursor + 1) % ORDEN_BARRIDA.len();
                        if f == Fuente::GitHub {
                            self.siguiente = siguiente;
                        } else {
                            self.cursores_fuentes.insert(f.id().into(), siguiente);
                        }
                    }
                }
                Err(e) => {
                    if e.contains("429") || e.contains("403") {
                        self.pausa_fuentes
                            .insert(f.id().into(), segundos() + 15 * 60);
                    }
                    errores.push(format!(
                        "{}: {}",
                        f.nombre(),
                        e.chars().take(160).collect::<String>()
                    ));
                    fallidas.push(f);
                }
            }
        }
        if !errores.is_empty() {
            r.aviso = Some(errores.join(" · "));
        }
        r
    }
}
/// Cursores populares curados (verificados) para que el filtro «Cursores» tenga resultados
/// reales incluso en modo offline o antes del primer barrido de red.
pub fn fichas_curadas_cursores() -> Vec<Ficha> {
    const CURADOS: &[(&str, &str, &str, u64, &str)] = &[
        (
            "ful1e5/Bibata_Cursor",
            "https://github.com/ful1e5/Bibata_Cursor",
            "Conjunto de cursores compacto y moderno de código abierto (Xcursor/HiDPI).",
            4421,
            "GPL-3.0",
        ),
        (
            "catppuccin/cursors",
            "https://github.com/catppuccin/cursors",
            "Cursores pastel suaves para GTK, KDE Plasma e Hyprland (Latte, Frappé, Macchiato, Mocha).",
            774,
            "GPL-2.0",
        ),
        (
            "ful1e5/BreezeX_Cursor",
            "https://github.com/ful1e5/BreezeX_Cursor",
            "Versión extendida del cursor Breeze de KDE con soporte HiDPI y múltiples tamaños.",
            496,
            "GPL-3.0",
        ),
        (
            "ful1e5/Google_Cursor",
            "https://github.com/ful1e5/Google_Cursor",
            "Tema de cursores limpio inspirado en Google para escritorios Linux.",
            464,
            "GPL-3.0",
        ),
        (
            "guillaumeboehm/Nordzy-cursors",
            "https://github.com/guillaumeboehm/Nordzy-cursors",
            "Cursores con estética minimalista inspirados en la paleta Nord.",
            330,
            "GPL-3.0",
        ),
        (
            "rose-pine/cursors",
            "https://github.com/rose-pine/cursors",
            "Cursores elegantes con la paleta Soho/Rosé Pine para Linux y Wayland.",
            190,
            "GPL-3.0",
        ),
    ];
    CURADOS
        .iter()
        .map(|(nombre, url, desc, estrellas, lic)| Ficha {
            candidato: Candidato {
                id: nombre.replace('/', "-").to_lowercase(),
                nombre_completo: (*nombre).to_string(),
                url: (*url).to_string(),
                descripcion: (*desc).to_string(),
                estrellas: *estrellas,
                licencia: Some((*lic).to_string()),
                preview_url: None,
            },
            categorias: vec!["cursores".into()],
            ultima_vez: u64::MAX - 1,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = r#"{"items":[{"full_name":"a/theme","html_url":"https://github.com/a/theme","description":"Tema","stargazers_count":4,"license":{"spdx_id":"MIT"}}]}"#;
    #[test]
    fn buscar_dolphin_consulta_palabra_y_filtra_emulador() {
        let mut e = Explorador::default();
        let r=e.barrer_texto("Dolphin",None,Some(Fuente::GitHub),|p|{
            assert!(p.url.contains("q=dolphin"));
            Ok(r#"{"items":[{"full_name":"a/dolphin","html_url":"https://github.com/a/dolphin","description":"KDE Dolphin service menu"},{"full_name":"x/dolphin","html_url":"https://github.com/x/dolphin","description":"Dolphin Wii emulator"}]}"#.into())
        }).unwrap();
        assert_eq!(r.nuevos, 1);
        assert!(e
            .fichas
            .values()
            .all(|f| f.categorias.contains(&"dolphin".to_string())));
    }
    #[test]
    fn barrida_deduplica_y_limita() {
        let mut e = Explorador::default();
        let r = e.barrer(None, |_| Ok(DATA.into()));
        assert_eq!(r.consultadas, 6);
        assert_eq!(r.nuevos, 1);
        assert_eq!(e.fichas.values().next().unwrap().categorias.len(), 6);
        assert_eq!(
            e.barrer(None, |_| panic!("no debe consultar")).consultadas,
            0
        );
    }
    #[test]
    fn conserva_resultados_si_falla_red() {
        let mut e = Explorador::default();
        let mut n = 0;
        let r = e.barrer(None, |_| {
            n += 1;
            if n == 1 {
                Ok(DATA.into())
            } else {
                Err("límite".into())
            }
        });
        assert_eq!(r.consultadas, 1);
        assert!(r.aviso.is_some());
        assert_eq!(e.fichas.len(), 1);
    }
    #[test]
    fn persistencia() {
        let mut e = Explorador::default();
        e.barrer(Some("iconos"), |_| Ok(DATA.into()));
        let p = std::env::temp_dir().join(format!("gea-explorador-{}.json", std::process::id()));
        guardar(&p, &e).unwrap();
        let leido = cargar(&p).unwrap();
        assert_eq!(leido.fichas.len(), 1);
        assert_eq!(leido.paginas["iconos"], 2);
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn barrida_multifuente_aisla_fallos() {
        let mut e = Explorador::default();
        let r = e.barrer_fuentes(Some("mascotas"), None, |p| {
            let u = &p.url;
            if u.contains("codeberg.org") {
                return Err("HTTP 429".into());
            }
            if u.contains("gitlab.com") {
                return Ok(
                    r#"[{"path_with_namespace":"b/pet","web_url":"https://gitlab.com/b/pet"}]"#
                        .into(),
                );
            }
            if u.contains("aur.archlinux.org") {
                return Ok(r#"{"results":[{"Name":"pet"}]}"#.into());
            }
            if u.contains("extensions.gnome.org") {
                return Ok(r#"{"results":[]}"#.into());
            }
            if u.contains("flathub.org") {
                return Ok(r#"{"hits":[]}"#.into());
            }
            if u.contains("api.pling.com") || u.contains("api.kde-look.org") {
                return Ok("<ocs><meta><statuscode>100</statuscode></meta><data/></ocs>".into());
            }
            Ok(DATA.into())
        });
        assert_eq!(r.consultadas, 7);
        assert_eq!(r.nuevos, 2); // El tema no corresponde a mascotas.
        assert!(e.pausa_fuentes["codeberg"] > segundos());
        e.ultima_barrida = 0;
        let r = e.barrer_fuentes(Some("mascotas"), Some(Fuente::Codeberg), |_| {
            panic!("pausa no respetada")
        });
        assert_eq!(r.consultadas, 0);
    }
    #[test]
    fn catalogo_migra_el_formato_anterior() {
        let j = r#"{"fichas":{},"paginas":{},"siguiente":0,"ultima_barrida":0}"#;
        let e: Explorador = serde_json::from_str(j).unwrap();
        assert_eq!(e.pausa_fuentes.len(), 0);
    }
    #[test]
    fn rotacion_visita_nuevas_fuentes_y_filtra_categorias() {
        let mut e = Explorador::default();
        let mut urls = Vec::new();
        for _ in 0..2 {
            e.ultima_barrida = 0;
            e.barrer_fuentes(None, None, |p| {
                urls.push(p.url.clone());
                Err("fixture".into())
            });
        }
        assert!(urls.iter().any(|u| u.contains("extensions.gnome.org")));
        assert!(urls.iter().any(|u| u.contains("flathub.org")));
        assert!(urls.iter().any(|u| u.contains("lemmy.world")));
        e.ultima_barrida = 0;
        assert_eq!(
            e.barrer_fuentes(Some("ia"), Some(Fuente::Lemmy), |_| panic!(
                "fuente incompatible"
            ))
            .consultadas,
            0
        );
    }
    #[test]
    fn clasificacion_real_no_etiqueta_cursores_como_dotfiles() {
        let mut f = Ficha {
            candidato: Candidato {
                id: "1".into(),
                nombre_completo: "Bibata-Cursor".into(),
                url: "https://github.com/ful1e5/Bibata_Cursor".into(),
                descripcion: "Modern cursor theme for Linux".into(),
                estrellas: 10,
                licencia: None,
                preview_url: None,
            },
            categorias: vec!["hyprland".into()],
            ultima_vez: 0,
        };
        assert_eq!(etiqueta_categoria_real(&f), "Cursores");
        assert!(es_widget_o_complemento(&f));
        f.candidato.nombre_completo = "mi-dotfiles".into();
        f.candidato.descripcion = "Hyprland dotfiles setup".into();
        f.candidato.url = "https://github.com/user/hypr-dots".into();
        assert_eq!(etiqueta_categoria_real(&f), "Dotfiles · Hyprland");
        assert!(!es_widget_o_complemento(&f));
    }

    #[test]
    fn fichas_curadas_cursores_estan_clasificadas_y_con_licencia() {
        let cur = fichas_curadas_cursores();
        assert!(cur.len() >= 5);
        for f in cur {
            assert_eq!(etiqueta_categoria_real(&f), "Cursores");
            assert!(f.categorias.iter().any(|c| c == "cursores"));
            assert!(f.candidato.licencia.is_some());
            assert!(f.candidato.url.starts_with("https://github.com/"));
        }
    }
}
