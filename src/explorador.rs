//! Catálogo local persistente de personalización. Solo consulta la API pública de GitHub;
//! no descarga ni ejecuta contenido al buscar. Las búsquedas se reparten entre categorías.
use crate::descubrir::{parsear_busqueda, Candidato};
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
];
const POR_BARRIDA: usize = 6;
const MAX_ENTRADAS: usize = 1500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ficha {
    pub candidato: Candidato,
    pub categorias: Vec<String>,
}
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Explorador {
    pub fichas: BTreeMap<String, Ficha>,
    paginas: BTreeMap<String, u32>,
    siguiente: usize,
    pub ultima_barrida: u64,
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
impl Explorador {
    pub fn requiere_actualizacion(&self) -> bool {
        segundos().saturating_sub(self.ultima_barrida) >= 6 * 3600
    }
    pub fn barrer<F>(&mut self, categoria: Option<&str>, mut consultar: F) -> Resumen
    where
        F: FnMut(&str) -> Result<String, String>,
    {
        let mut r = Resumen::default();
        // Separación de barridas: máximo 6 llamadas del límite de 10/min sin autenticar.
        if self.ultima_barrida != 0 && segundos().saturating_sub(self.ultima_barrida) < 60 {
            r.aviso =
                Some("Espera 60 segundos entre barridas para respetar el límite de GitHub.".into());
            return r;
        }
        let consultas: Vec<_> = if let Some(id) = categoria {
            CATEGORIAS
                .iter()
                .filter(|(k, _, _)| *k == id)
                .copied()
                .collect()
        } else {
            (0..POR_BARRIDA)
                .map(|i| {
                    *CATEGORIAS
                        .iter()
                        .find(|(k, _, _)| {
                            *k == ORDEN_BARRIDA[(self.siguiente + i) % ORDEN_BARRIDA.len()]
                        })
                        .expect("categoría definida")
                })
                .collect()
        };
        if consultas.is_empty() {
            r.aviso = Some("Categoría desconocida".into());
            return r;
        }
        self.ultima_barrida = segundos();
        for (clave, _, consulta) in consultas {
            let pagina = self.paginas.get(clave).copied().unwrap_or(1);
            let url=format!("https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page=24&page={pagina}",consulta.replace(' ',"+"));
            match consultar(&url).and_then(|s| parsear_busqueda(&s)) {
                Ok(resultados) => {
                    r.consultadas += 1;
                    for c in resultados {
                        let Ok((dueno, repo)) = crate::biblioteca::parsear_url_github(&c.url)
                        else {
                            continue;
                        };
                        let identidad = format!("{}/{}", dueno.to_lowercase(), repo.to_lowercase());
                        if let Some(f) = self.fichas.get_mut(&identidad) {
                            if !f.categorias.iter().any(|k| k == clave) {
                                f.categorias.push(clave.into());
                            }
                            f.candidato = c;
                        } else if self.fichas.len() < MAX_ENTRADAS {
                            self.fichas.insert(
                                identidad,
                                Ficha {
                                    candidato: c,
                                    categorias: vec![clave.into()],
                                },
                            );
                            r.nuevos += 1;
                        }
                    }
                    self.paginas
                        .insert(clave.into(), if pagina >= 10 { 1 } else { pagina + 1 });
                    if categoria.is_none() {
                        self.siguiente = (self.siguiente + 1) % CATEGORIAS.len();
                    }
                }
                Err(e) => {
                    r.aviso = Some(format!("Barrida interrumpida: {e}"));
                    break;
                }
            }
        }
        r
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = r#"{"items":[{"full_name":"a/theme","html_url":"https://github.com/a/theme","description":"Tema","stargazers_count":4,"license":{"spdx_id":"MIT"}}]}"#;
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
}
