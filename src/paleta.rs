//! Paletas de color sin interpretar código de terceros.
//! Vitreus publica sus colores actuales en palette.plm; Gea únicamente lee los literales.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);
impl Rgb {
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
    pub fn leer(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(Self(
            u8::from_str_radix(&s[..2], 16).ok()?,
            u8::from_str_radix(&s[2..4], 16).ok()?,
            u8::from_str_radix(&s[4..], 16).ok()?,
        ))
    }
    fn mezcla(self, b: Self, t: f32) -> Self {
        let f = |a: u8, b: u8| (a as f32 * (1. - t) + b as f32 * t).round().clamp(0., 255.) as u8;
        Self(f(self.0, b.0), f(self.1, b.1), f(self.2, b.2))
    }
    fn luminancia(self) -> f32 {
        let f = |a: u8| {
            let v = a as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }
    pub fn contraste(self, b: Self) -> f32 {
        let (a, b) = (self.luminancia(), b.luminancia());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}
const NEGRO: Rgb = Rgb(0, 0, 0);
const BLANCO: Rgb = Rgb(255, 255, 255);
fn legible(c: Rgb, fondos: &[Rgb]) -> Rgb {
    let peor = |c: Rgb| {
        fondos
            .iter()
            .map(|b| c.contraste(*b))
            .fold(f32::INFINITY, f32::min)
    };
    if peor(c) >= 4.5 {
        return c;
    }
    let extremo = if peor(NEGRO) >= peor(BLANCO) {
        NEGRO
    } else {
        BLANCO
    };
    for i in 1..=20 {
        let p = c.mezcla(extremo, i as f32 / 20.);
        if peor(p) >= 4.5 {
            return p;
        }
    }
    extremo
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paleta {
    pub ink: Rgb,
    pub faint: Rgb,
    pub mint: Rgb,
    pub mintlo: Rgb,
    pub minthi: Rgb,
    pub onmint: Rgb,
    pub tint: Rgb,
    pub panel: Rgb,
    pub deep: Rgb,
    pub off: Rgb,
    pub alert: Rgb,
}
impl Paleta {
    pub fn desde_color(color: Rgb, claro: bool) -> Self {
        let base = if claro {
            Rgb(248, 249, 250)
        } else {
            Rgb(12, 15, 20)
        };
        let tint = base.mezcla(color, if claro { 0.12 } else { 0.30 });
        let panel = tint.mezcla(if claro { BLANCO } else { Rgb(85, 89, 99) }, 0.22);
        let deep = tint.mezcla(if claro { Rgb(210, 216, 225) } else { NEGRO }, 0.16);
        let off = tint.mezcla(if claro { NEGRO } else { BLANCO }, 0.28);
        let ink = legible(
            if claro {
                Rgb(22, 28, 34)
            } else {
                Rgb(245, 247, 250)
            },
            &[tint, panel, deep],
        );
        let faint = legible(tint.mezcla(ink, 0.70), &[tint, panel, deep]);
        let mint = legible(color, &[tint, panel, deep]);
        let onmint = legible(if claro { BLANCO } else { NEGRO }, &[mint]);
        Self {
            ink,
            faint,
            mint,
            mintlo: mint.mezcla(NEGRO, 0.18),
            minthi: mint.mezcla(BLANCO, 0.22),
            onmint,
            tint,
            panel,
            deep,
            off,
            alert: legible(Rgb(238, 85, 91), &[tint, panel]),
        }
    }
    pub fn desde_imagen(p: &Path) -> Result<Self, String> {
        let m = fs::metadata(p).map_err(|e| e.to_string())?;
        if !m.is_file() || m.len() > 50 * 1024 * 1024 {
            return Err("Selecciona una imagen menor de 50 MiB".into());
        }
        let mut r = image::ImageReader::open(p)
            .map_err(|e| e.to_string())?
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limites = image::Limits::default();
        limites.max_image_width = Some(8192);
        limites.max_image_height = Some(8192);
        limites.max_alloc = Some(256 * 1024 * 1024);
        r.limits(limites);
        let imagen = r
            .decode()
            .map_err(|e| e.to_string())?
            .thumbnail(64, 64)
            .to_rgb8();
        let size = imagen.width() * imagen.height();
        if size == 0 {
            return Err("Imagen vacía".into());
        }
        // Histograma RGB de 512 cubetas: evita promediar tonos opuestos y perder todo el color.
        let mut cubetas = [(0u64, [0u64; 3]); 512];
        let mut media = [0u64; 3];
        for p in imagen.pixels() {
            let [r, g, b] = p.0;
            let (_, s, v) = crate::color::a_hsv(r, g, b);
            let peso = (1. + s * 5. * v) as u64;
            let i = (r as usize / 32) * 64 + (g as usize / 32) * 8 + b as usize / 32;
            cubetas[i].0 += peso;
            for (j, a) in [r, g, b].iter().enumerate() {
                cubetas[i].1[j] += *a as u64 * peso;
                media[j] += *a as u64;
            }
        }
        let (peso, suma) = cubetas
            .iter()
            .max_by_key(|(w, _)| *w)
            .ok_or("Imagen sin datos de color")?;
        let peso_seguro = (*peso).max(1);
        let c = Rgb(
            (suma[0] / peso_seguro) as u8,
            (suma[1] / peso_seguro) as u8,
            (suma[2] / peso_seguro) as u8,
        );
        let medio = Rgb(
            (media[0] / size as u64) as u8,
            (media[1] / size as u64) as u8,
            (media[2] / size as u64) as u8,
        );
        Ok(Self::desde_color(c, medio.luminancia() > 0.55))
    }
    pub fn desde_vitreus(texto: &str) -> Result<Self, String> {
        if texto.len() > 32 * 1024 {
            return Err("Paleta demasiado grande".into());
        }
        let mut m = BTreeMap::new();
        for l in texto.lines() {
            let l = l.split("//").next().unwrap_or("").trim();
            let Some(s) = l.strip_prefix("let ") else {
                continue;
            };
            let Some((clave, v)) = s.split_once('=') else {
                continue;
            };
            if let Some(rgb) = Rgb::leer(v.trim()) {
                m.insert(clave.trim(), rgb);
            }
        }
        let c = |k: &str| {
            m.get(k)
                .copied()
                .ok_or_else(|| format!("Falta el color literal {k} de Vitreus"))
        };
        Ok(Self {
            ink: c("ink")?,
            faint: c("faint")?,
            mint: c("mint")?,
            mintlo: c("mintlo")?,
            minthi: c("minthi")?,
            onmint: c("onmint")?,
            tint: c("tint")?,
            panel: c("panel")?,
            deep: c("deep")?,
            off: c("off")?,
            alert: c("alert")?,
        })
    }
    pub fn css(&self) -> String {
        let fondos = [self.tint, self.panel, self.deep];
        let ink = legible(self.ink, &fondos);
        let faint = legible(self.faint, &fondos);
        let accent = legible(self.mint, &fondos);
        let onaccent = legible(self.onmint, &[accent]);
        let pares = [
            ("gea_fondo", self.tint),
            ("gea_superficie", self.panel),
            ("gea_superficie_alt", self.deep),
            ("gea_borde", self.off),
            ("gea_texto", ink),
            ("gea_texto_secundario", faint),
            ("gea_acento", accent),
            ("gea_texto_sobre_acento", onaccent),
            ("gea_aviso", legible(Rgb(210, 166, 35), &fondos)),
            ("gea_error", legible(self.alert, &fondos)),
            ("gea_exito", legible(Rgb(51, 175, 95), &fondos)),
        ];
        pares
            .iter()
            .map(|(k, v)| format!("@define-color {k} {};", v.hex()))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn toml_vitreus(&self) -> String {
        let pares = [
            ("ink", self.ink),
            ("faint", self.faint),
            ("mint", self.mint),
            ("mintlo", self.mintlo),
            ("minthi", self.minthi),
            ("onmint", self.onmint),
            ("tint", self.tint),
            ("panel", self.panel),
            ("deep", self.deep),
            ("off", self.off),
            ("alert", self.alert),
        ];
        format!(
            "name = \"Gea adaptativa\"\nfrom = \"Gea\"\n\n[palette]\n{}\n",
            pares
                .iter()
                .map(|(k, v)| format!("{k} = \"{}\"", v.hex()))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}
pub fn ruta_vitreus() -> Option<PathBuf> {
    // La instalación de Vitreus lee ~/.config/pleamar/vitreus-palettes, según su plantilla y bin/vitreus-palettes.
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config/pleamar/shells/vitreus/palette.plm"))
}
pub fn leer_vitreus() -> Result<Paleta, String> {
    let p = ruta_vitreus().ok_or("Sin directorio HOME")?;
    let m = fs::metadata(&p).map_err(|_| "No se detectó la paleta de Vitreus".to_string())?;
    if m.len() > 32 * 1024 {
        return Err("Paleta demasiado grande".into());
    }
    Paleta::desde_vitreus(&fs::read_to_string(p).map_err(|e| e.to_string())?)
}
/// Exporta una paleta nueva a un directorio autorizado por el usuario. No modifica los archivos
/// palette.plm ni wm-palette.plm que Iris genera, ni activa la paleta.
pub fn exportar(p: &Paleta, dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    use std::io::Write;
    let base = "gea-adaptativa";
    for i in 0..1000 {
        let n = if i == 0 {
            base.to_owned()
        } else {
            format!("{base}-{i}")
        };
        let ruta = dir.join(format!("{n}.toml"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ruta)
        {
            Ok(mut f) => {
                if let Err(e) = f.write_all(p.toml_vitreus().as_bytes()) {
                    let _ = fs::remove_file(&ruta);
                    return Err(e.to_string());
                }
                return Ok(ruta);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Demasiadas paletas exportadas".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn azul_y_gris_legibles() {
        for c in [
            Rgb(30, 90, 210),
            Rgb(128, 128, 128),
            Rgb(255, 0, 0),
            Rgb(0, 0, 0),
            Rgb(255, 255, 255),
        ] {
            for claro in [true, false] {
                let p = Paleta::desde_color(c, claro);
                assert!(p.ink.contraste(p.panel) >= 4.5);
                assert!(p.onmint.contraste(p.mint) >= 4.5);
            }
        }
    }
    #[test]
    fn no_interpreta_codigo_solo_roles() {
        let src="library Palette {\nlet ink = #aabbcc\nlet faint = #aabbcc\nlet mint = #2277ff\nlet mintlo = #2266ff\nlet minthi = #3399ff\nlet onmint = #000000\nlet tint = #111111\nlet panel = #222222\nlet deep = #101010\nlet off = #444444\nlet alert = #ff5566\n}";
        let p = Paleta::desde_vitreus(src).unwrap();
        assert_eq!(p.mint, Rgb(34, 119, 255));
        assert!(p.css().contains("#111111"));
        assert!(p.toml_vitreus().contains("[palette]"));
        assert!(Paleta::desde_vitreus("let mint = run(\"bad\")").is_err());
    }
    #[test]
    fn exportar_no_sobrescribe() {
        let d = std::env::temp_dir().join(format!("gea-paleta-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let p = Paleta::desde_color(Rgb(0, 80, 200), false);
        let a = exportar(&p, &d).unwrap();
        let b = exportar(&p, &d).unwrap();
        assert_ne!(a, b);
        fs::remove_dir_all(d).unwrap();
    }
}
