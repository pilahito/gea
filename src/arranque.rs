//! Módulo de pantalla de inicio de sesión (SDDM): lectura de temas instalados,
//! catálogo curado de estilos (cristal esmerilado, fondo animado, relojes grandes,
//! botones translúcidos, temporada/anime) y gestión segura con copia de seguridad previa.

use crate::{biblioteca, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemaSddm {
    pub id: String,
    pub nombre: String,
    pub origen: String,
    pub estilo: String,
    pub descripcion: String,
    pub ruta_local: Option<PathBuf>,
    pub url_proyecto: Option<String>,
    pub soporta_fondo_animado: bool,
    pub cristal_esmerilado: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoSddm {
    pub tema_actual: Option<String>,
    pub sddm_instalado: bool,
    pub temas_locales: Vec<TemaSddm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespaldoSddm {
    pub fecha_unix: u64,
    pub tema_anterior: Option<String>,
    pub contenido_conf_anterior: Option<String>,
}

pub fn dir_respaldos_sddm() -> PathBuf {
    rutas::dir_datos().join("sddm-backups")
}

pub fn dir_temas_usuario_sddm() -> PathBuf {
    rutas::dir_datos().join("sddm-themes")
}

pub fn id_tema_seguro(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.starts_with('.')
        && !id.contains(['/', '\\', '\0', '\n', '\r', ';'])
}

/// Catálogo curado de estilos SDDM (solo informativo y seguro; no ejecuta instaladores).
pub fn catalogo_estilos_sddm() -> Vec<TemaSddm> {
    vec![
        TemaSddm {
            id: "sddm-astronaut-theme".into(),
            nombre: "Astronaut (Cristal esmerilado)".into(),
            origen: "Catálogo curado".into(),
            estilo: "Frosted glass · reloj grande · botones translúcidos".into(),
            descripcion: "Tema SDDM moderno en Qt6 con blur configurable, reloj tipográfico grande y soporte para fondos animados.".into(),
            ruta_local: None,
            url_proyecto: Some("https://github.com/Keyitdev/sddm-astronaut-theme".into()),
            soporta_fondo_animado: true,
            cristal_esmerilado: true,
        },
        TemaSddm {
            id: "silent-sddm".into(),
            nombre: "Silent SDDM".into(),
            origen: "Catálogo curado".into(),
            estilo: "Minimalista · cristal · animaciones suaves".into(),
            descripcion: "Pantalla de acceso limpia y personalizable para Hyprland/Wayland/KDE con fondos dinámicos y tipografía cuidada.".into(),
            ruta_local: None,
            url_proyecto: Some("https://github.com/uiriansan/SilentSDDM".into()),
            soporta_fondo_animado: true,
            cristal_esmerilado: true,
        },
        TemaSddm {
            id: "where-is-my-sddm-theme".into(),
            nombre: "Where is my SDDM theme?".into(),
            origen: "Catálogo curado".into(),
            estilo: "Ultraligero · tipografía y anime/temporada".into(),
            descripcion: "Diseño muy ligero ideal para fondos ilustrados, anime o estaciones del año con botones limpios.".into(),
            ruta_local: None,
            url_proyecto: Some("https://github.com/stepanzubkov/where-is-my-sddm-theme".into()),
            soporta_fondo_animado: false,
            cristal_esmerilado: false,
        },
        TemaSddm {
            id: "sugar-candy".into(),
            nombre: "Sugar Candy".into(),
            origen: "Catálogo curado".into(),
            estilo: "Clásico translúcido · frosted glass".into(),
            descripcion: "Tema clásico adaptable con desenfoque tipo cristal esmerilado y formulario translúcido.".into(),
            ruta_local: None,
            url_proyecto: Some("https://framagit.org/MarianArlt/sddm-sugar-candy".into()),
            soporta_fondo_animado: false,
            cristal_esmerilado: true,
        },
    ]
}

/// Parsea `Current=<tema>` dentro de la sección `[Theme]` de un archivo `sddm.conf`.
pub fn parsear_tema_actual_conf(contenido: &str) -> Option<String> {
    let mut en_theme = false;
    for linea in contenido.lines() {
        let t = linea.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            en_theme = t[1..t.len() - 1].trim().eq_ignore_ascii_case("theme");
            continue;
        }
        if en_theme {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case("current") {
                    let valor = v.trim();
                    if !valor.is_empty() {
                        return Some(valor.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Lista carpetas de temas SDDM en un directorio sin seguir enlaces simbólicos.
pub fn listar_temas_en_dir(dir: &Path, etiqueta_origen: &str) -> Vec<TemaSddm> {
    let mut salida = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return salida;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let id = e.file_name().to_string_lossy().into_owned();
        if !id_tema_seguro(&id) {
            continue;
        }
        let conf = p.join("theme.conf");
        let desc = if conf.is_file() {
            "Tema local con theme.conf detectado.".to_string()
        } else {
            "Carpeta de tema SDDM local.".to_string()
        };
        let mut cristal = false;
        let mut animado = false;
        if let Ok(txt) = fs::read_to_string(&conf) {
            let low = txt.to_ascii_lowercase();
            cristal = low.contains("blur");
            animado = low.contains(".mp4") || low.contains(".gif") || low.contains("video");
        }
        salida.push(TemaSddm {
            nombre: id.clone(),
            id,
            origen: etiqueta_origen.to_string(),
            estilo: if animado {
                "Fondo animado / dinámico".into()
            } else if cristal {
                "Cristal esmerilado".into()
            } else {
                "Tema local".into()
            },
            descripcion: desc,
            ruta_local: Some(p),
            url_proyecto: None,
            soporta_fondo_animado: animado,
            cristal_esmerilado: cristal,
        });
    }
    salida.sort_by(|a, b| a.id.cmp(&b.id));
    salida
}

/// Detecta el estado actual de SDDM en el sistema en modo solo lectura.
pub fn detectar_estado_sddm() -> EstadoSddm {
    let sddm_instalado =
        Path::new("/usr/bin/sddm").exists() || Path::new("/usr/share/sddm").exists();
    let mut tema_actual = None;
    for ruta in [
        "/etc/sddm.conf.d/gea-theme.conf",
        "/etc/sddm.conf.d/kde_settings.conf",
        "/etc/sddm.conf.d/theme.conf",
        "/etc/sddm.conf",
    ] {
        if let Ok(txt) = fs::read_to_string(ruta) {
            if let Some(t) = parsear_tema_actual_conf(&txt) {
                tema_actual = Some(t);
                break;
            }
        }
    }
    let mut temas_locales = listar_temas_en_dir(Path::new("/usr/share/sddm/themes"), "Sistema");
    temas_locales.extend(listar_temas_en_dir(&dir_temas_usuario_sddm(), "Usuario"));
    EstadoSddm {
        tema_actual,
        sddm_instalado,
        temas_locales,
    }
}

/// Genera el contenido seguro de `/etc/sddm.conf.d/gea-theme.conf` para un tema validado.
pub fn generar_snippet_sddm(tema_id: &str) -> Result<String, String> {
    if !id_tema_seguro(tema_id) {
        return Err(format!("identificador de tema SDDM inválido: {tema_id}"));
    }
    Ok(format!(
        "# Generado por Gea (reversible)\n[Theme]\nCurrent={tema_id}\n"
    ))
}

/// Guarda un respaldo previo de la selección de SDDM en `$XDG_DATA_HOME/gea/sddm-backups/`.
pub fn guardar_respaldo_sddm(
    dir_respaldos: &Path,
    tema_anterior: Option<&str>,
    contenido_conf_anterior: Option<&str>,
) -> Result<PathBuf, String> {
    if fs::symlink_metadata(dir_respaldos).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("la carpeta de respaldos SDDM no puede ser un enlace simbólico".into());
    }
    let sello = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let resp = RespaldoSddm {
        fecha_unix: sello,
        tema_anterior: tema_anterior.map(String::from),
        contenido_conf_anterior: contenido_conf_anterior.map(String::from),
    };
    let ruta = dir_respaldos.join(format!("sddm-{sello}.json"));
    biblioteca::guardar_json(&ruta, &resp)?;
    Ok(ruta)
}

/// Devuelve el último respaldo SDDM disponible para restauración segura.
pub fn ultimo_respaldo_sddm(dir_respaldos: &Path) -> Option<RespaldoSddm> {
    let rd = fs::read_dir(dir_respaldos).ok()?;
    let mut rutas: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
        })
        .collect();
    rutas.sort();
    let ultima = rutas.pop()?;
    let bytes = fs::read(ultima).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Devuelve los comandos exactos (informativos, sin ejecutar `sudo` silencioso) para aplicar
/// o restaurar un tema SDDM tras haber guardado la copia de seguridad en disco.
pub fn comandos_aplicar_sddm(tema_id: &str) -> Result<String, String> {
    if !id_tema_seguro(tema_id) {
        return Err(format!("identificador de tema SDDM inválido: {tema_id}"));
    }
    Ok(format!(
        "sudo install -Dm644 /dev/stdin /etc/sddm.conf.d/gea-theme.conf <<'EOF'\n[Theme]\nCurrent={tema_id}\nEOF"
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir_tmp(n: &str) -> PathBuf {
        let s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("gea-sddm-{n}-{s}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn parsea_tema_actual_y_rechaza_ids_peligrosos() {
        let conf = "[General]\nDisplayServer=wayland\n\n[Theme]\n# comentario\nCurrent=breeze\n";
        assert_eq!(parsear_tema_actual_conf(conf).as_deref(), Some("breeze"));
        assert!(generar_snippet_sddm("sddm-astronaut").is_ok());
        assert!(generar_snippet_sddm("../etc/passwd").is_err());
        assert!(generar_snippet_sddm("a;rm -rf /").is_err());
    }

    #[test]
    fn lista_temas_locales_y_gestiona_respaldo() {
        let d = dir_tmp("temas");
        let t1 = d.join("mi-cristal");
        fs::create_dir_all(&t1).unwrap();
        fs::write(t1.join("theme.conf"), "blur=true\n").unwrap();
        let encontrados = listar_temas_en_dir(&d, "Usuario");
        assert_eq!(encontrados.len(), 1);
        assert!(encontrados[0].cristal_esmerilado);

        let bdir = d.join("backups");
        guardar_respaldo_sddm(&bdir, Some("breeze"), Some("[Theme]\nCurrent=breeze\n")).unwrap();
        let r = ultimo_respaldo_sddm(&bdir).unwrap();
        assert_eq!(r.tema_anterior.as_deref(), Some("breeze"));
        let _ = fs::remove_dir_all(d);
    }
}
