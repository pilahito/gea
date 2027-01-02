//! Complementos del robot: el tiempo, lo que el usuario le pide recordar, frases enseñadas y
//! consultas a Wikipedia. Cada uno se enciende o se apaga en sus ajustes.

use crate::{idioma::dos, robot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    pub tiempo: bool,
    pub memoria: bool,
    /// Manda a Wikipedia el tema de las preguntas «¿qué es…?». Apagado salvo que se pida.
    pub wikipedia: bool,
    pub ciudad: String,
    pub lat: f64,
    pub lon: f64,
    pub recuerdos: Vec<String>,
    /// Frase enseñada → orden conocida.
    pub atajos: BTreeMap<String, String>,
}

impl Default for Extras {
    fn default() -> Self {
        Extras {
            tiempo: true,
            memoria: true,
            wikipedia: false,
            ciudad: String::new(),
            lat: 0.0,
            lon: 0.0,
            recuerdos: Vec::new(),
            atajos: BTreeMap::new(),
        }
    }
}

const MAX_RECUERDOS: usize = 30;

/// Descarga un JSON; los parámetros van codificados y nunca por la shell.
fn pedir(url: &str, datos: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--max-time", "8", "--proto", "=https", "--get"])
        .args(["-A", "Gea (github.com/pilahito/gea)"]);
    for (k, v) in datos {
        c.arg("--data-urlencode").arg(format!("{k}={v}"));
    }
    let o = c
        .arg(url)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(dos(
            "No tengo conexión para mirarlo.",
            "I have no connection to check.",
        )
        .into());
    }
    serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())
}

pub fn poner_ciudad(nombre: &str) -> Result<String, String> {
    let v = pedir(
        "https://geocoding-api.open-meteo.com/v1/search",
        &[
            ("name", nombre),
            ("count", "1"),
            ("language", dos("es", "en")),
        ],
    )?;
    let r = &v["results"][0];
    let (Some(n), Some(lat), Some(lon)) = (
        r["name"].as_str(),
        r["latitude"].as_f64(),
        r["longitude"].as_f64(),
    ) else {
        return Err(format!(
            "{} «{nombre}».",
            dos("No encuentro la ciudad", "I can't find the city")
        ));
    };
    robot::cambiar_extras(|e| {
        e.ciudad = n.to_string();
        e.lat = lat;
        e.lon = lon;
    })?;
    let zona = r["admin1"].as_str().unwrap_or_default();
    Ok(format!(
        "{} {n}{}.",
        dos("Apuntado: tu ciudad es", "Noted: your city is"),
        if zona.is_empty() || zona == n {
            String::new()
        } else {
            format!(" ({zona})")
        }
    ))
}

fn cielo(codigo: i64) -> &'static str {
    match codigo {
        0 => dos("despejado", "clear"),
        1 | 2 => dos("algo de nubes", "partly cloudy"),
        3 => dos("nublado", "cloudy"),
        45 | 48 => dos("niebla", "fog"),
        51..=57 => dos("llovizna", "drizzle"),
        61..=67 | 80..=82 => dos("lluvia", "rain"),
        71..=77 | 85 | 86 => dos("nieve", "snow"),
        95..=99 => dos("tormenta", "thunderstorm"),
        _ => dos("tiempo variable", "variable weather"),
    }
}

fn frase_tiempo(v: &serde_json::Value, ciudad: &str, dia: usize) -> Option<String> {
    let d = &v["daily"];
    let n = |k: &str| d[k][dia].as_f64();
    let (max, min) = (n("temperature_2m_max")?, n("temperature_2m_min")?);
    let lluvia = n("precipitation_probability_max").unwrap_or(0.0);
    let c = cielo(d["weather_code"][dia].as_i64()?);
    let inicio = if dia == 0 {
        format!(
            "{} {ciudad} {} {:.0} °C, {}. {} {c}",
            dos("Ahora en", "Right now in"),
            dos("hay", "it is"),
            v["current"]["temperature_2m"].as_f64()?,
            cielo(v["current"]["weather_code"].as_i64()?),
            dos("Hoy,", "Today,")
        )
    } else {
        format!("{} {ciudad}, {c}", dos("Mañana en", "Tomorrow in"))
    };
    Some(format!(
        "{inicio}, {} {min:.0} {} {max:.0} °C. {} {lluvia:.0} %.",
        dos("de", "from"),
        dos("a", "to"),
        dos("Probabilidad de lluvia:", "Chance of rain:")
    ))
}

pub fn tiempo(dia: usize) -> Result<String, String> {
    let e = robot::extras();
    if !e.tiempo {
        return Err(dos(
            "Tengo apagado el complemento del tiempo. Enciéndelo en Ajustes.",
            "The weather add-on is off. Turn it on in Settings.",
        )
        .into());
    }
    if e.ciudad.is_empty() {
        return Ok(dos(
            "¿En qué ciudad estás? Dime, por ejemplo: «mi ciudad es Valencia».",
            "Which city are you in? Say, for example: \"my city is London\".",
        )
        .into());
    }
    let v = pedir(
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", &e.lat.to_string()),
            ("longitude", &e.lon.to_string()),
            ("current", "temperature_2m,weather_code"),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max",
            ),
            ("forecast_days", "2"),
            ("timezone", "auto"),
        ],
    )?;
    frase_tiempo(&v, &e.ciudad, dia).ok_or_else(|| {
        dos(
            "No entiendo el parte del tiempo.",
            "I can't read the forecast.",
        )
        .into()
    })
}

pub fn recordar(t: &str) -> Result<String, String> {
    if !robot::extras().memoria {
        return Err(dos(
            "Tengo apagada la memoria. Enciéndela en Ajustes.",
            "My memory is off. Turn it on in Settings.",
        )
        .into());
    }
    let t: String = t.trim().chars().take(200).collect();
    robot::cambiar_extras(|e| {
        e.recuerdos.retain(|r| *r != t);
        e.recuerdos.push(t.clone());
        let sobran = e.recuerdos.len().saturating_sub(MAX_RECUERDOS);
        e.recuerdos.drain(..sobran);
    })?;
    Ok(format!("{} {t}.", dos("Me lo guardo:", "I'll remember:")))
}

/// Lo que recuerda y las frases aprendidas.
pub fn que_recuerdas() -> String {
    let e = robot::extras();
    let mut v = e.recuerdos.clone();
    v.extend(e.atajos.iter().map(|(k, o)| format!("«{k}» → {o}")));
    if v.is_empty() {
        dos(
            "Todavía nada. Dime «recuerda que…».",
            "Nothing yet. Say \"remember that…\".",
        )
        .into()
    } else {
        format!("{} {}.", dos("Recuerdo:", "I remember:"), v.join("; "))
    }
}

/// Olvida lo que contenga ese texto; vacío = todo.
pub fn olvidar(t: &str) -> Result<String, String> {
    let t = t.trim().to_lowercase();
    let mut n = 0;
    robot::cambiar_extras(|e| {
        let antes = e.recuerdos.len() + e.atajos.len();
        e.recuerdos.retain(|r| !r.to_lowercase().contains(&t));
        e.atajos.retain(|k, _| !k.contains(&t));
        n = antes - e.recuerdos.len() - e.atajos.len();
    })?;
    if n == 0 {
        return Err(dos("No recordaba nada de eso.", "I had nothing about that.").into());
    }
    Ok(dos("Olvidado.", "Forgotten.").into())
}

pub fn aprender(frase: &str, orden: &str) -> Result<String, String> {
    robot::cambiar_extras(|e| {
        e.atajos.insert(frase.into(), orden.into());
    })?;
    Ok(format!(
        "{} «{frase}» {} «{orden}».",
        dos("Aprendido: cuando digas", "Learned: when you say"),
        dos("haré", "I'll do")
    ))
}

/// Tema de una pregunta de saber: «¿quién fue Cervantes?» → «Cervantes».
pub fn tema_de_saber(texto: &str) -> Option<String> {
    let t = texto
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string();
    let bajo = t.to_lowercase();
    if bajo.len() != t.len() {
        return None;
    }
    for p in [
        "qué es ",
        "que es ",
        "qué son ",
        "que son ",
        "quién es ",
        "quien es ",
        "quién fue ",
        "quien fue ",
        "qué significa ",
        "que significa ",
        "qué fue ",
        "que fue ",
        "háblame de ",
        "hablame de ",
        "what is ",
        "who is ",
        "who was ",
    ] {
        if bajo.starts_with(p) {
            let mut r = t[p.len()..].trim();
            for a in ["un ", "una ", "el ", "la ", "los ", "las ", "the ", "a "] {
                if r.to_lowercase().starts_with(a) {
                    r = r[a.len()..].trim();
                    break;
                }
            }
            // «¿Qué es eso?» o «¿quién eres?» van para la charla.
            let vago = ["eso", "esto", "aquello", "tu", "tú", "mi", "that", "this"];
            return (r.chars().count() > 2 && !vago.contains(&r.to_lowercase().as_str()))
                .then(|| r.to_string());
        }
    }
    None
}

/// Lo que dice Wikipedia, para que la IA conteste con datos y no de memoria.
pub fn wikipedia(tema: &str) -> Option<String> {
    let v = pedir(
        &format!("https://{}.wikipedia.org/w/api.php", dos("es", "en")),
        &[
            ("action", "query"),
            ("format", "json"),
            ("formatversion", "2"),
            ("generator", "search"),
            ("gsrlimit", "1"),
            ("gsrsearch", tema),
            ("prop", "extracts"),
            ("exintro", "1"),
            ("explaintext", "1"),
        ],
    )
    .ok()?;
    let p = &v["query"]["pages"][0];
    let texto: String = p["extract"].as_str()?.trim().chars().take(900).collect();
    (!texto.is_empty()).then(|| format!("{}: {texto}", p["title"].as_str().unwrap_or(tema)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_parte_se_dice_en_una_frase() {
        let v = serde_json::json!({
            "current": {"temperature_2m": 11.4, "weather_code": 3},
            "daily": {"weather_code": [61, 0], "temperature_2m_max": [12.0, 10.2],
                "temperature_2m_min": [6.1, 5.0], "precipitation_probability_max": [80, 0]}
        });
        let hoy = frase_tiempo(&v, "Soria", 0).unwrap();
        assert!(
            hoy.contains("Soria") && hoy.contains("11 °C") && hoy.contains("80 %"),
            "{hoy}"
        );
        assert!(frase_tiempo(&v, "Soria", 1).unwrap().contains("10 °C"));
        assert!(frase_tiempo(&serde_json::json!({}), "x", 0).is_none());
    }

    #[test]
    fn solo_busca_cuando_se_pregunta_por_algo() {
        assert_eq!(
            tema_de_saber("¿Quién fue Cervantes?"),
            Some("Cervantes".into())
        );
        assert_eq!(
            tema_de_saber("qué es un agujero negro"),
            Some("agujero negro".into())
        );
        assert_eq!(tema_de_saber("¿qué es eso?"), None);
        assert_eq!(tema_de_saber("que tal"), None);
    }
}
