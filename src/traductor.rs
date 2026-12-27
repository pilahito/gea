//! Traductor universal seguro de dotfiles y shells (QML, PLM, TOML, JSON, Lua, Python, Conf).
//! - Detecta cadenas de interfaz visibles (cirílico/ruso, CJK, inglés, español) sin tocar código ni rutas.
//! - Incluye glosario offline integrado (RU→ES/EN, EN→ES) para ajustes de escritorio habituales.
//! - Solo simula por defecto; al aplicar crea copia de seguridad, valida symlinks y escribe atómicamente.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdiomaOrigen {
    Ruso,
    Cjk,
    Ingles,
    Espanol,
    Desconocido,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdiomaDestino {
    Es,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HallazgoTraduccion {
    pub archivo: PathBuf,
    pub linea: usize,
    pub original: String,
    pub sugerencia: Option<String>,
    pub origen: IdiomaOrigen,
}

#[derive(Debug, Default, Clone)]
pub struct InformeTraduccion {
    pub archivos_escaneados: usize,
    pub hallazgos: Vec<HallazgoTraduccion>,
    pub traducibles: usize,
    pub pendientes_ia: usize,
}

/// Extensiones de archivos de configuración / interfaz soportadas.
pub const EXTENSIONES_UI: &[&str] = &[
    "qml", "plm", "js", "py", "lua", "toml", "json", "jsonc", "yaml", "yml", "conf", "css", "sh",
    "rasi", "yuck",
];

/// Glosario offline: `(original, es, en)`.
const GLOSARIO_ESCRITORIO: &[(&str, &str, &str)] = &[
    // Ruso (alpora / poly-shell / shells Wayland)
    (
        "Обзор рабочих столов",
        "Vista general de escritorios",
        "Workspace overview",
    ),
    (
        "Открыть обзор жестом вверх",
        "Abrir vista general deslizando arriba",
        "Open overview with swipe up",
    ),
    ("Настройки", "Ajustes", "Settings"),
    ("Внешний вид", "Apariencia", "Appearance"),
    ("Оформление", "Apariencia", "Appearance"),
    ("Громкость", "Volumen", "Volume"),
    ("Звук", "Sonido", "Sound"),
    ("Микрофон", "Micrófono", "Microphone"),
    ("Яркость", "Brillo", "Brightness"),
    ("Ночной свет", "Luz nocturna", "Night light"),
    ("Сеть", "Red", "Network"),
    ("Авиарежим", "Modo avión", "Airplane mode"),
    ("Батарея", "Batería", "Battery"),
    ("Питание", "Energía", "Power"),
    ("Погода", "Clima", "Weather"),
    ("Календарь", "Calendario", "Calendar"),
    ("Задачи", "Tareas", "Tasks"),
    ("Заметки", "Notas", "Notes"),
    ("Таймер", "Temporizador", "Timer"),
    ("Обои", "Fondos", "Wallpapers"),
    ("Фон", "Fondo", "Wallpaper"),
    ("Горячие клавиши", "Atajos", "Shortcuts"),
    ("Клавиатура", "Teclado", "Keyboard"),
    ("Уведомления", "Notificaciones", "Notifications"),
    ("Буфер обмена", "Portapapeles", "Clipboard"),
    ("Поиск", "Buscar", "Search"),
    ("Приложения", "Aplicaciones", "Applications"),
    ("Закрыть", "Cerrar", "Close"),
    ("Отмена", "Cancelar", "Cancel"),
    ("Сохранить", "Guardar", "Save"),
    ("Применить", "Aplicar", "Apply"),
    ("Удалить", "Eliminar", "Delete"),
    ("Сбросить", "Restablecer", "Reset"),
    ("Готово", "Listo", "Done"),
    ("Назад", "Atrás", "Back"),
    ("Далее", "Siguiente", "Next"),
    ("Выход", "Salir", "Exit"),
    ("Перезагрузка", "Reiniciar", "Reboot"),
    ("Выключение", "Apagar", "Shutdown"),
    ("Блокировка", "Bloquear", "Lock"),
    ("Сон", "Suspender", "Sleep"),
    ("Снимок экрана", "Captura de pantalla", "Screenshot"),
    ("Тишина", "No molestar", "Do not disturb"),
    ("Прозрачность", "Opacidad", "Opacity"),
    ("Скругление", "Redondeo", "Rounding"),
    ("Отступы", "Espaciado", "Spacing"),
    ("Анимации", "Animaciones", "Animations"),
    ("Язык", "Idioma", "Language"),
    ("Рабочий стол", "Escritorio", "Desktop"),
    ("Рабочие столы", "Escritorios", "Workspaces"),
    ("Панель", "Panel", "Panel"),
    ("Док", "Dock", "Dock"),
    ("Виджеты", "Widgets", "Widgets"),
    ("Система", "Sistema", "System"),
    ("Обновления", "Actualizaciones", "Updates"),
    // Inglés común de docks / barras / shells
    ("New window", "Nueva ventana", "New window"),
    (
        "Close all windows",
        "Cerrar todas las ventanas",
        "Close all windows",
    ),
    ("Close window", "Cerrar ventana", "Close window"),
    ("Force close", "Forzar cierre", "Force close"),
    ("Pin", "Anclar", "Pin"),
    ("Unpin", "Desanclar", "Unpin"),
    ("Toggle floating", "Alternar flotante", "Toggle floating"),
    ("Fullscreen", "Pantalla completa", "Fullscreen"),
    ("Settings", "Ajustes", "Settings"),
    ("Appearance", "Apariencia", "Appearance"),
    ("Wallpapers", "Fondos", "Wallpapers"),
    ("Applications", "Aplicaciones", "Applications"),
    ("Notifications", "Notificaciones", "Notifications"),
    ("Clipboard", "Portapapeles", "Clipboard"),
    ("Shutdown", "Apagar", "Shutdown"),
    ("Reboot", "Reiniciar", "Reboot"),
    ("Lock screen", "Bloquear pantalla", "Lock screen"),
    ("Log out", "Cerrar sesión", "Log out"),
    ("Do not disturb", "No molestar", "Do not disturb"),
    ("Brightness", "Brillo", "Brightness"),
    ("Volume", "Volumen", "Volume"),
    ("Network", "Red", "Network"),
    ("Battery", "Batería", "Battery"),
    ("Weather", "Clima", "Weather"),
    ("Calendar", "Calendario", "Calendar"),
];

/// Detecta si el texto contiene caracteres cirílicos, CJK o si es texto latino común.
pub fn detectar_idioma(texto: &str) -> IdiomaOrigen {
    let mut tiene_cirilico = false;
    let mut tiene_cjk = false;
    let mut tiene_diacritico_es = false;
    let mut tiene_latino = false;
    for ch in texto.chars() {
        let u = ch as u32;
        if (0x0400..=0x04FF).contains(&u) {
            tiene_cirilico = true;
        } else if (0x4E00..=0x9FFF).contains(&u)
            || (0x3040..=0x30FF).contains(&u)
            || (0xAC00..=0xD7AF).contains(&u)
        {
            tiene_cjk = true;
        } else if matches!(
            ch,
            'á' | 'é'
                | 'í'
                | 'ó'
                | 'ú'
                | 'ñ'
                | 'ü'
                | 'Á'
                | 'É'
                | 'Í'
                | 'Ó'
                | 'Ú'
                | 'Ñ'
                | '¿'
                | '¡'
        ) {
            tiene_diacritico_es = true;
        } else if ch.is_ascii_alphabetic() {
            tiene_latino = true;
        }
    }
    if tiene_cirilico {
        IdiomaOrigen::Ruso
    } else if tiene_cjk {
        IdiomaOrigen::Cjk
    } else if tiene_diacritico_es {
        IdiomaOrigen::Espanol
    } else if tiene_latino {
        IdiomaOrigen::Ingles
    } else {
        IdiomaOrigen::Desconocido
    }
}

/// Busca una traducción exacta en el glosario offline (respetando mayúsculas/minúsculas).
pub fn traducir_glosario(texto: &str, destino: IdiomaDestino) -> Option<&'static str> {
    let limpio = texto.trim();
    for (orig, es, en) in GLOSARIO_ESCRITORIO {
        if limpio == *orig {
            let out = match destino {
                IdiomaDestino::Es => *es,
                IdiomaDestino::En => *en,
            };
            return if out == limpio { None } else { Some(out) };
        }
    }
    None
}

fn extension_soportada(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONES_UI.contains(&e.to_ascii_lowercase().as_str()))
}

/// Extrae literales entre comillas dobles en una línea evitando rutas/URLs/hex.
fn extraer_literales_ui(linea: &str) -> Vec<String> {
    let trimmed = linea.trim();
    if trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with("import ") {
        return Vec::new();
    }
    let mut out = Vec::new();
    let chars: Vec<char> = linea.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            let mut j = i + 1;
            let mut buf = String::new();
            while j < chars.len() {
                if chars[j] == '\\' && j + 1 < chars.len() {
                    buf.push(chars[j]);
                    buf.push(chars[j + 1]);
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    break;
                }
                buf.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && es_cadena_ui_valida(&buf) {
                out.push(buf);
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

fn es_cadena_ui_valida(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 2
        || t.starts_with("http://")
        || t.starts_with("https://")
        || t.starts_with('/')
        || t.starts_with('#')
        || t.starts_with("qrc:")
        || t.starts_with("file:")
    {
        return false;
    }
    t.chars().any(char::is_alphabetic)
}

/// Analiza un directorio en modo solo lectura (sin seguir symlinks) buscando textos traducibles.
pub fn escanear_directorio(raiz: &Path, destino: IdiomaDestino) -> InformeTraduccion {
    let mut inf = InformeTraduccion::default();
    let mut cola: VecDeque<(PathBuf, u32)> = VecDeque::from([(raiz.to_path_buf(), 0)]);
    while let Some((dir, prof)) = cola.pop_front() {
        let Ok(meta) = fs::symlink_metadata(&dir) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                continue;
            };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                let nombre = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if prof < 5 && !matches!(nombre, ".git" | "__pycache__" | "node_modules" | "target")
                {
                    cola.push_back((p, prof + 1));
                }
            } else if m.is_file() && m.len() <= 512 * 1024 && extension_soportada(&p) {
                inf.archivos_escaneados += 1;
                if let Ok(txt) = fs::read_to_string(&p) {
                    for (idx, linea) in txt.lines().enumerate() {
                        for lit in extraer_literales_ui(linea) {
                            let origen = detectar_idioma(&lit);
                            let necesita = match destino {
                                IdiomaDestino::Es => {
                                    matches!(origen, IdiomaOrigen::Ruso | IdiomaOrigen::Cjk)
                                        || (origen == IdiomaOrigen::Ingles
                                            && traducir_glosario(&lit, destino).is_some())
                                }
                                IdiomaDestino::En => {
                                    matches!(origen, IdiomaOrigen::Ruso | IdiomaOrigen::Cjk)
                                }
                            };
                            if !necesita {
                                continue;
                            }
                            let sug = traducir_glosario(&lit, destino).map(ToOwned::to_owned);
                            if sug.is_some() {
                                inf.traducibles += 1;
                            } else {
                                inf.pendientes_ia += 1;
                            }
                            inf.hallazgos.push(HallazgoTraduccion {
                                archivo: p.clone(),
                                linea: idx + 1,
                                original: lit,
                                sugerencia: sug,
                                origen,
                            });
                        }
                    }
                }
            }
        }
    }
    inf
}

/// Aplica de forma atómica únicamente las traducciones confirmadas del glosario,
/// guardando copia `.bak-trad` previa y rechazando symlinks.
pub fn aplicar_glosario_en_dir(raiz: &Path, destino: IdiomaDestino) -> Result<usize, String> {
    let inf = escanear_directorio(raiz, destino);
    let mut por_archivo: BTreeMap<PathBuf, Vec<(String, String)>> = BTreeMap::new();
    for h in inf.hallazgos {
        if let Some(sug) = h.sugerencia {
            por_archivo
                .entry(h.archivo)
                .or_default()
                .push((h.original, sug));
        }
    }
    let mut reemplazos_totales = 0usize;
    for (archivo, pares) in por_archivo {
        let meta = fs::symlink_metadata(&archivo)
            .map_err(|e| format!("No se pudo leer {}: {e}", archivo.display()))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let orig = fs::read_to_string(&archivo)
            .map_err(|e| format!("No se pudo leer {}: {e}", archivo.display()))?;
        let mut nuevo = orig.clone();
        let mut cambios_archivo = 0usize;
        for (a, b) in pares {
            let buscar = format!("\"{a}\"");
            let poner = format!("\"{b}\"");
            if nuevo.contains(&buscar) {
                nuevo = nuevo.replace(&buscar, &poner);
                cambios_archivo += 1;
            }
        }
        if cambios_archivo == 0 || nuevo == orig {
            continue;
        }
        let bak = archivo.with_extension(format!(
            "{}.bak-trad",
            archivo
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("txt")
        ));
        if !bak.exists() {
            fs::write(&bak, &orig)
                .map_err(|e| format!("No se pudo crear respaldo {}: {e}", bak.display()))?;
        }
        let tmp = archivo.with_extension("gea-trad.tmp");
        fs::write(&tmp, &nuevo)
            .map_err(|e| format!("No se pudo escribir temporal {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &archivo).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("No se pudo actualizar {}: {e}", archivo.display())
        })?;
        reemplazos_totales += cambios_archivo;
    }
    Ok(reemplazos_totales)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp(nombre: &str) -> PathBuf {
        let s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!("gea-trad-{nombre}-{s}"));
        let _ = fs::create_dir_all(&p);
        p
    }

    #[test]
    fn detecta_idiomas_y_traduce_glosario_ru_y_en() {
        assert_eq!(detectar_idioma("Обзор рабочих столов"), IdiomaOrigen::Ruso);
        assert_eq!(detectar_idioma("桌面设置"), IdiomaOrigen::Cjk);
        assert_eq!(detectar_idioma("Configuración"), IdiomaOrigen::Espanol);
        assert_eq!(detectar_idioma("Settings"), IdiomaOrigen::Ingles);
        assert_eq!(
            traducir_glosario("Обзор рабочих столов", IdiomaDestino::Es),
            Some("Vista general de escritorios")
        );
        assert_eq!(
            traducir_glosario("Настройки", IdiomaDestino::En),
            Some("Settings")
        );
        assert_eq!(
            traducir_glosario("Close all windows", IdiomaDestino::Es),
            Some("Cerrar todas las ventanas")
        );
    }

    #[test]
    fn escanea_y_aplica_con_respaldo_sin_seguir_symlinks() {
        let base = tmp("apply");
        let qml = base.join("shell.qml");
        fs::write(
            &qml,
            r#"import Quickshell
Item {
    description: "Обзор рабочих столов"
    text: "Настройки"
    unknown: "Уникальная фраза без словаря"
    url: "https://example.com"
}
"#,
        )
        .unwrap();
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&qml, base.join("link.qml"));

        let inf = escanear_directorio(&base, IdiomaDestino::Es);
        assert_eq!(inf.archivos_escaneados, 1);
        assert_eq!(inf.traducibles, 2);
        assert_eq!(inf.pendientes_ia, 1);

        let n = aplicar_glosario_en_dir(&base, IdiomaDestino::Es).unwrap();
        assert_eq!(n, 2);
        let salida = fs::read_to_string(&qml).unwrap();
        assert!(salida.contains("\"Vista general de escritorios\""));
        assert!(salida.contains("\"Ajustes\""));
        assert!(salida.contains("\"Уникальная фраза без словаря\""));
        assert!(base.join("shell.qml.bak-trad").is_file());
        let _ = fs::remove_dir_all(&base);
    }
}
