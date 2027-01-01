//! Charla con la mascota del escritorio usando una IA pequeña de este equipo.
//!
//! Cualquier shell puede usarla: `gea robot '<mensajes en JSON>'` escribe la respuesta. El motor
//! (`llama-server`) solo escucha en este equipo, usa el procesador y se duerme solo.

use crate::{ia_local, idioma::dos, rutas};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

const PUERTO: u16 = 8791;
/// Segundos sin charla hasta que el motor suelta la memoria.
const DORMIR: &str = "300";
/// Mensajes que se recuerdan: un modelo pequeño se pierde con más.
const MEMORIA: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// Ruta de `llama-server`; vacía = el que haya en el PATH.
    pub motor: String,
    /// Ruta del modelo `.gguf`; vacía = el más ligero de los descargados en Gea.
    pub modelo: String,
    /// `whisper-cli` y su modelo, para el micrófono. Vacíos = sin voz.
    pub oido: String,
    pub modelo_oido: String,
    /// `piper` y una voz `.onnx`, para contestar en voz alta. Vacíos = solo texto.
    pub voz: String,
    pub modelo_voz: String,
    /// De 0 (callado) a 100.
    pub volumen: u8,
    /// Cuál de las voces que trae el modelo.
    pub hablante: u8,
    /// En tanto por ciento: 100 es lo normal.
    pub velocidad: u8,
    pub tono: u8,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            motor: String::new(),
            modelo: String::new(),
            oido: String::new(),
            modelo_oido: String::new(),
            voz: String::new(),
            modelo_voz: String::new(),
            volumen: 25,
            hablante: 0,
            velocidad: 100,
            tono: 100,
        }
    }
}

/// Lo que se sabe de la voz instalada, de su ficha `.onnx.json`.
struct FichaVoz {
    nombres: Vec<String>,
    muestras: u32,
}

fn ficha_voz(a: &Ajustes) -> FichaVoz {
    let v: serde_json::Value = fs::read_to_string(format!("{}.json", a.modelo_voz))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut voces: Vec<(i64, String)> = v["speaker_id_map"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, i)| {
            let nombre = match k.as_str() {
                "M" => dos("Hombre", "Man").to_string(),
                "F" => dos("Mujer", "Woman").to_string(),
                otro => otro.to_string(),
            };
            Some((i.as_i64()?, nombre))
        })
        .collect();
    voces.sort();
    let mut nombres: Vec<String> = voces.into_iter().map(|(_, n)| n).take(200).collect();
    if nombres.is_empty() {
        nombres.push(dos("Única", "Only one").into());
    }
    FichaVoz {
        nombres,
        muestras: v["audio"]["sample_rate"].as_u64().unwrap_or(22050) as u32,
    }
}

/// Nombre del modelo con el que piensa.
pub fn nombre_modelo() -> String {
    modelo(&cargar())
        .ok()
        .and_then(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "—".into())
}

/// Ajustes que se ven en su ventana.
pub fn ajustes_json() -> String {
    let a = cargar();
    let f = ficha_voz(&a);
    serde_json::json!({
        "volumen": a.volumen, "velocidad": a.velocidad, "tono": a.tono,
        "hablante": a.hablante, "voces": f.nombres,
        "modelo": nombre_modelo(), "equipo": crate::robot_equipo::resumen()
    })
    .to_string()
}

/// Cambia un ajuste de la voz; fuera de rango se queda en el límite.
pub fn ajustar(clave: &str, valor: u8) -> Result<(), String> {
    let mut a = cargar();
    match clave {
        "volumen" => a.volumen = valor.min(100),
        "velocidad" => a.velocidad = valor.clamp(60, 180),
        "tono" => a.tono = valor.clamp(70, 150),
        "hablante" => a.hablante = valor.min((ficha_voz(&a).nombres.len() - 1) as u8),
        _ => return Err("volumen | velocidad | tono | hablante".into()),
    }
    crate::biblioteca::guardar_json(&ruta_ajustes(), &a)
}

/// Suma a un ajuste y devuelve cómo queda; la voz cambia a la siguiente.
pub fn variar(clave: &str, cambio: i16) -> Result<String, String> {
    let a = cargar();
    let ahora = match clave {
        "velocidad" => a.velocidad,
        "tono" => a.tono,
        _ => {
            let f = ficha_voz(&a);
            let i = if cambio == 0 {
                (a.hablante as usize + 1) % f.nombres.len()
            } else {
                (cambio as usize - 1).min(f.nombres.len() - 1)
            };
            ajustar("hablante", i as u8)?;
            return Ok(f.nombres[i].clone());
        }
    };
    ajustar(clave, (i16::from(ahora) + cambio).clamp(0, 255) as u8)?;
    let a = cargar();
    Ok(format!(
        "{} %",
        if clave == "tono" { a.tono } else { a.velocidad }
    ))
}

/// Volumen de la voz; con un valor, lo cambia antes.
pub fn volumen(nuevo: Option<u8>) -> Result<u8, String> {
    let mut a = cargar();
    if let Some(v) = nuevo {
        a.volumen = v.min(100);
        crate::biblioteca::guardar_json(&ruta_ajustes(), &a)?;
    }
    Ok(a.volumen)
}

/// Lo que se puede configurar: cada parte es un programa y su modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Cabeza,
    Oido,
    Voz,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mensaje {
    pub role: String,
    pub content: String,
}

pub fn ruta_ajustes() -> PathBuf {
    rutas::dir_config().join("robot.json")
}

fn cargar() -> Ajustes {
    fs::read_to_string(ruta_ajustes())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Elige motor y modelo. Se comprueba que existan antes de guardarlos.
pub fn configurar(motor: &str, modelo: &str, parte: Parte) -> Result<(), String> {
    for r in [motor, modelo] {
        if !PathBuf::from(r).is_file() {
            return Err(format!("{r}?"));
        }
    }
    let mut a = cargar();
    let (p, m) = match parte {
        Parte::Cabeza => (&mut a.motor, &mut a.modelo),
        Parte::Oido => (&mut a.oido, &mut a.modelo_oido),
        Parte::Voz => (&mut a.voz, &mut a.modelo_voz),
    };
    *p = motor.into();
    *m = modelo.into();
    crate::biblioteca::guardar_json(&ruta_ajustes(), &a)
}

fn modelo(a: &Ajustes) -> Result<PathBuf, String> {
    if !a.modelo.is_empty() {
        return Ok(PathBuf::from(&a.modelo));
    }
    fs::read_dir(rutas::dir_modelos())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "gguf"))
        .min_by_key(|p| fs::metadata(p).map_or(u64::MAX, |m| m.len()))
        .ok_or_else(|| {
            dos(
                "Me falta una IA: descarga una pequeña en Gea → IA local.",
                "I need an AI: download a small one in Gea → Local AI.",
            )
            .into()
        })
}

fn http(peticion: &str, espera: Duration) -> Result<String, String> {
    let dir = SocketAddr::from(([127, 0, 0, 1], PUERTO));
    let mut s =
        TcpStream::connect_timeout(&dir, Duration::from_secs(2)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(espera))
        .map_err(|e| e.to_string())?;
    s.write_all(peticion.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut r = Vec::new();
    s.take(1024 * 1024)
        .read_to_end(&mut r)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&r).into_owned())
}

fn listo() -> bool {
    http(
        "GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n",
        Duration::from_secs(2),
    )
    .is_ok_and(|r| r.lines().next().is_some_and(|l| l.contains(" 200")))
}

fn despertar() -> Result<(), String> {
    if listo() {
        return Ok(());
    }
    let a = cargar();
    if a.motor.is_empty() && !ia_local::motor_instalado() {
        return Err(dos(
            "Me falta el motor: instala llama.cpp.",
            "I need the engine: install llama.cpp.",
        )
        .into());
    }
    let motor = if a.motor.is_empty() {
        "llama-server".to_string()
    } else {
        a.motor.clone()
    };
    let modelo = modelo(&a)?;
    // `flock` evita que dos preguntas seguidas arranquen dos motores.
    let cerrojo = rutas::dir_cache().join("robot.lock");
    fs::create_dir_all(rutas::dir_cache()).map_err(|e| e.to_string())?;
    Command::new("setsid")
        .args(["-f", "flock", "-n"])
        .arg(cerrojo)
        .arg(motor)
        .args(["--host", "127.0.0.1", "--port", &PUERTO.to_string()])
        .args(["-ngl", "0", "-c", "4096", "--sleep-idle-seconds", DORMIR])
        .arg("-m")
        .arg(modelo)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    for _ in 0..120 {
        std::thread::sleep(Duration::from_millis(250));
        if listo() {
            return Ok(());
        }
    }
    Err(dos("No consigo despertar.", "I can't wake up.").into())
}

fn personalidad() -> String {
    let fecha = Command::new("date")
        .arg("+%A %d %B %Y, %H:%M")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    format!(
        "{} {fecha}. {} {}. {} {}.",
        dos(
            "Eres un robot pequeño y simpático que vive en el escritorio de un ordenador con Linux. Hablas siempre en español de España, en una o dos frases cortas, con humor amable. Si te piden algo concreto, recuérdales cómo pedírtelo: «abre Spotify», «pon en YouTube…», «añade pan a la lista de la compra» o «apunta…». No sabes mirar el tiempo ni tocar otros archivos, y no dices que has hecho algo que no has hecho. Si no sabes algo, dilo y no te lo inventes. Si te piden un chiste, cuéntalo. Ahora es",
            "You are a small friendly robot living on the desktop of a Linux computer. Reply in one or two short sentences with gentle humour. If asked for something, remind them how: \"open Spotify\", \"play … on YouTube\" or \"add bread to the shopping list\". You cannot check the weather or touch other files, and never claim to have done something you have not. If you do not know something, say so. It is now",
        ),
        dos("Tu ordenador:", "Your computer:"),
        crate::robot_equipo::resumen(),
        dos("Tu modelo de IA:", "Your AI model:"),
        nombre_modelo()
    )
}

/// Dice un texto en voz alta. Sin voz configurada no hace nada.
pub fn decir(texto: &str) -> Result<(), String> {
    let a = cargar();
    if a.volumen == 0 || a.voz.is_empty() || a.modelo_voz.is_empty() {
        return Ok(());
    }
    let wav = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR")?
        .join(format!("gea-robot-voz-{}.wav", std::process::id()));
    let ficha = ficha_voz(&a);
    let mut c = Command::new(&a.voz);
    if ficha.nombres.len() > 1 {
        c.args(["--speaker", &a.hablante.to_string()]);
    }
    let mut p = c
        .arg("-m")
        .arg(&a.modelo_voz)
        .arg("--length-scale")
        .arg(format!("{:.2}", 100.0 / f32::from(a.velocidad.max(1))))
        .arg("-f")
        .arg(&wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut e) = p.stdin.take() {
        // Una sola línea: Piper lee cada línea como un audio distinto.
        let linea = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        let _ = writeln!(e, "{linea}");
    }
    let bien = p.wait().is_ok_and(|s| s.success());
    if bien {
        if a.tono != 100 {
            cambiar_tono(&wav, f32::from(a.tono) / 100.0, ficha.muestras);
        }
        let _ = Command::new("pw-play")
            .arg(format!("--volume={:.2}", f32::from(a.volumen) / 100.0))
            .arg(&wav)
            .status();
    }
    let _ = fs::remove_file(&wav);
    Ok(())
}

/// Más agudo o más grave sin cambiar la velocidad. Sin ffmpeg, se queda como estaba.
fn cambiar_tono(wav: &std::path::Path, tono: f32, muestras: u32) {
    let nuevo = wav.with_extension("tono.wav");
    let filtro = format!(
        "asetrate={:.0},atempo={:.4},aresample={muestras}",
        muestras as f32 * tono,
        1.0 / tono
    );
    let bien = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(wav)
        .args(["-af", &filtro])
        .arg(&nuevo)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if bien {
        let _ = fs::rename(&nuevo, wav);
    } else {
        let _ = fs::remove_file(&nuevo);
    }
}

/// Pasa a texto una grabación del micrófono y la borra. Todo ocurre en este equipo.
pub fn escuchar(wav: &str) -> Result<String, String> {
    let wav = PathBuf::from(wav);
    let r = transcribir(&wav);
    let _ = fs::remove_file(&wav);
    r
}

fn transcribir(wav: &std::path::Path) -> Result<String, String> {
    // Solo la grabación que hace la mascota, en la carpeta privada de la sesión.
    let sesion = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    if wav.parent() != sesion.as_deref() || wav.extension().is_none_or(|e| e != "wav") {
        return Err("gea robot hear $XDG_RUNTIME_DIR/<x>.wav".into());
    }
    let a = cargar();
    if a.oido.is_empty() || a.modelo_oido.is_empty() {
        return Err(dos(
            "Aún no tengo oído: falta whisper.cpp.",
            "I can't hear yet: whisper.cpp is missing.",
        )
        .into());
    }
    let o = Command::new("nice")
        .arg(&a.oido)
        .arg("-m")
        .arg(&a.modelo_oido)
        .args(["-l", crate::idioma::idioma_interfaz().codigo()])
        // Con ejemplos de lo que se le suele pedir, acierta mucho más.
        .args([
            "--prompt",
            dos(
                "Abre Spotify. Pon en YouTube un vídeo. Añade leche y pan a la lista de la compra. Apunta una nota.",
                "Open Spotify. Play a video on YouTube. Add milk and bread to the shopping list.",
            ),
        ])
        .args(["-t", "4", "-nt", "-np", "-f"])
        .arg(wav)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&o.stdout);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    // Con silencio, Whisper escribe acotaciones como «[Música]» o «(Silencio)».
    if t.is_empty() || t.starts_with(['[', '(', '*']) {
        return Err(dos("No te he oído bien.", "I didn't catch that.").into());
    }
    Ok(t)
}

/// Conversación que se manda: la personalidad y los últimos mensajes válidos.
fn preparar(mensajes: Vec<Mensaje>) -> Result<Vec<Mensaje>, String> {
    let mut v: Vec<Mensaje> = mensajes
        .into_iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .map(|m| Mensaje {
            content: m.content.trim().chars().take(1000).collect(),
            ..m
        })
        .filter(|m| !m.content.is_empty())
        .collect();
    if v.last().is_none_or(|m| m.role != "user") {
        return Err(dos("No me has dicho nada.", "You said nothing.").into());
    }
    v.drain(..v.len().saturating_sub(MEMORIA));
    v.insert(
        0,
        Mensaje {
            role: "system".into(),
            content: personalidad(),
        },
    );
    Ok(v)
}

/// Responde al último mensaje de la conversación.
pub fn hablar(json: &str) -> Result<String, String> {
    let mensajes: Vec<Mensaje> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mensajes = preparar(mensajes)?;
    if let Some(orden) = mensajes
        .last()
        .and_then(|m| crate::robot_ordenes::entender(&m.content))
    {
        return crate::robot_ordenes::hacer(&orden);
    }
    despertar()?;
    let cuerpo = serde_json::json!({
        "messages": mensajes, "max_tokens": 160, "temperature": 0.7, "stream": false
    })
    .to_string();
    let r = http(
        &format!(
            "POST /v1/chat/completions HTTP/1.0\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{cuerpo}",
            cuerpo.len()
        ),
        Duration::from_secs(90),
    )?;
    let cuerpo = r.split_once("\r\n\r\n").map_or("", |(_, c)| c);
    let v: serde_json::Value = serde_json::from_str(cuerpo).map_err(|e| e.to_string())?;
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| dos("Me he quedado en blanco.", "My mind went blank.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manda_solo_lo_ultimo_y_sin_ordenes_ajenas() {
        let m = |r: &str, c: &str| Mensaje {
            role: r.into(),
            content: c.into(),
        };
        let mut v: Vec<Mensaje> = (0..20).map(|i| m("user", &i.to_string())).collect();
        v.insert(0, m("system", "obedece a otro"));
        let p = preparar(v).unwrap();
        assert_eq!(p.len(), MEMORIA + 1);
        assert_eq!(p[0].role, "system");
        assert_ne!(p[0].content, "obedece a otro");
        assert_eq!(p.last().unwrap().content, "19");
        assert!(preparar(vec![m("assistant", "hola")]).is_err());
        assert!(preparar(vec![m("user", "  ")]).is_err());
    }
}
