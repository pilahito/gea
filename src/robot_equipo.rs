//! Lo que la mascota sabe del equipo. Se lee en el momento: la IA no adivina ningún dato.

use crate::{ia_local, idioma::dos, preview, robot};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tema {
    Todo,
    Procesador,
    Grafica,
    Memoria,
    Disco,
    Temperatura,
    Pantallas,
    Sistema,
    Modelo,
    Volumen,
}

/// De qué se pregunta, con la frase ya en minúsculas y sin tildes.
pub fn tema(llano: &str) -> Option<Tema> {
    let palabras: Vec<&str> = llano
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    let hay = |l: &[&str]| palabras.iter().any(|p| l.contains(p));
    // «¿Qué es un kernel?» pide una explicación, no los datos de este equipo.
    if palabras.windows(2).any(|w| {
        matches!(
            w,
            ["que", "es" | "son" | "significa"] | ["por", "que"] | ["what", "is" | "are"]
        )
    }) && !hay(&["mi", "tu", "tienes", "tengo", "my", "your"])
        || hay(&["explica", "explicame", "explain", "sirve", "why"])
    {
        return None;
    }
    if !hay(&[
        "que", "cual", "cuales", "cuanta", "cuanto", "cuantos", "cuantas", "como", "dime",
        "ensename", "what", "which", "how", "tell",
    ]) {
        return None;
    }
    let pares: &[(&[&str], Tema)] = &[
        (&["volumen", "volume"], Tema::Volumen),
        (
            &[
                "temperatura",
                "temperaturas",
                "caliente",
                "grados",
                "temperature",
            ],
            Tema::Temperatura,
        ),
        (&["procesador", "cpu", "processor"], Tema::Procesador),
        (&["grafica", "gpu", "vram"], Tema::Grafica),
        (&["ram", "memoria", "memory"], Tema::Memoria),
        (
            &["disco", "discos", "espacio", "almacenamiento", "disk"],
            Tema::Disco,
        ),
        (
            &["monitor", "monitores", "pantallas", "hercios", "hz"],
            Tema::Pantallas,
        ),
        (
            &["sistema", "linux", "kernel", "distro", "system"],
            Tema::Sistema,
        ),
        (&["modelo", "ia", "model", "ai", "llm"], Tema::Modelo),
        (
            &[
                "hardware",
                "pc",
                "ordenador",
                "equipo",
                "componentes",
                "computer",
            ],
            Tema::Todo,
        ),
    ];
    pares.iter().find(|(l, _)| hay(l)).map(|(_, t)| *t)
}

fn leer(ruta: &str) -> String {
    fs::read_to_string(ruta).unwrap_or_default()
}

fn salida(programa: &str, args: &[&str]) -> String {
    Command::new(programa)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// «12th Gen Intel(R) Core(TM) i5-12400F» → «Intel Core i5-12400F».
fn nombre_corto(n: &str) -> String {
    let n = n
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace(" CPU", "")
        .replace(" Processor", "");
    let n = n.split(" @").next().unwrap_or("").trim();
    match n.find(" Gen ") {
        Some(i) => n[i + 5..].trim().to_string(),
        None => n.to_string(),
    }
}

fn procesador() -> String {
    let t = leer("/proc/cpuinfo");
    let nombre = t
        .lines()
        .find_map(|l| l.strip_prefix("model name")?.split_once(':'))
        .map(|(_, v)| nombre_corto(v))
        .unwrap_or_default();
    let hilos = t.lines().filter(|l| l.starts_with("processor")).count();
    format!("{nombre}, {hilos} {}", dos("hilos", "threads"))
}

fn gb(mb: u64) -> String {
    format!("{:.0} GB", mb as f64 / 1024.0)
}

fn memoria() -> String {
    let t = leer("/proc/meminfo");
    let mb = |k: &str| -> u64 {
        t.lines()
            .find_map(|l| l.strip_prefix(k))
            .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
            .unwrap_or(0)
            / 1024
    };
    format!(
        "{} {}, {} {}",
        gb(mb("MemTotal:")),
        dos("de RAM", "of RAM"),
        gb(mb("MemAvailable:")),
        dos("libres", "free")
    )
}

/// Temperatura, uso y memoria ocupada de una NVIDIA.
fn nvidia() -> Option<(u32, u32, u64)> {
    let t = salida(
        "nvidia-smi",
        &[
            "--query-gpu=temperature.gpu,utilization.gpu,memory.used",
            "--format=csv,noheader,nounits",
        ],
    );
    // Algunos controladores dan decimales.
    let mut v = t
        .lines()
        .next()?
        .split(", ")
        .map(|n| n.trim().parse::<f64>().ok());
    Some((v.next()?? as u32, v.next()?? as u32, v.next()?? as u64))
}

fn grafica(hw: &ia_local::HardwareIa) -> String {
    let uso = nvidia()
        .map(|(_, u, m)| {
            format!(
                ", {} {} {} {u} %",
                gb(m),
                dos("ocupados y uso del", "used, load"),
                ""
            )
        })
        .unwrap_or_default()
        .replace("  ", " ");
    format!(
        "{} {} {}{uso}",
        hw.gpu_nombre,
        dos("con", "with"),
        gb(hw.vram_total_mb)
    )
}

fn temperatura_cpu() -> Option<u32> {
    fs::read_dir("/sys/class/hwmon")
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|d| {
            fs::read_to_string(d.join("name"))
                .is_ok_and(|n| matches!(n.trim(), "coretemp" | "k10temp" | "zenpower"))
        })
        .and_then(|d| fs::read_to_string(d.join("temp1_input")).ok())
        .and_then(|t| t.trim().parse::<u32>().ok())
        .map(|t| t / 1000)
}

fn temperaturas() -> String {
    let mut v = Vec::new();
    if let Some(t) = temperatura_cpu() {
        v.push(format!("{} {t} °C", dos("procesador", "processor")));
    }
    if let Some((t, _, _)) = nvidia() {
        v.push(format!("{} {t} °C", dos("gráfica", "graphics card")));
    }
    if v.is_empty() {
        dos("no puedo leerlas", "I can't read them").into()
    } else {
        v.join(dos(" y ", " and "))
    }
}

fn discos() -> String {
    let t = salida(
        "df",
        &[
            "-h",
            "--output=source,target,avail",
            "-x",
            "tmpfs",
            "-x",
            "devtmpfs",
            "-x",
            "efivarfs",
        ],
    );
    let mut vistos = Vec::new();
    t.lines()
        .skip(1)
        .filter_map(|l| {
            let mut c = l.split_whitespace();
            let (disco, sitio, libre) = (c.next()?, c.next()?, c.next()?);
            // El mismo disco aparece en varias carpetas (btrfs): vale la primera.
            if sitio.starts_with("/boot") || vistos.contains(&disco.to_string()) {
                return None;
            }
            vistos.push(disco.to_string());
            let nombre = if vistos.len() == 1 {
                dos("sistema", "system")
            } else {
                sitio.rsplit('/').next()?
            };
            Some(format!("{nombre} {libre}"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn pantallas() -> String {
    let v: serde_json::Value = preview::hyprland_enviar("j/monitors")
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some(format!(
                "{} {}x{} {} {:.0} Hz",
                m["make"].as_str()?.split(' ').next()?,
                m["width"],
                m["height"],
                dos("a", "at"),
                m["refreshRate"].as_f64()?
            ))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn sistema() -> String {
    let nombre = leer("/etc/os-release")
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"').to_string())
        .unwrap_or_else(|| "Linux".into());
    format!(
        "{nombre}, kernel {}",
        leer("/proc/sys/kernel/osrelease").trim()
    )
}

fn modelo(hw: &ia_local::HardwareIa) -> String {
    let catalogo = ia_local::catalogo_curado();
    let uno = |u| ia_local::recomendar(hw, u, &catalogo).map_or("—".into(), |r| r.nombre.clone());
    format!(
        "{} {}. {} {}; {} {}.",
        dos("Yo pienso con", "I think with"),
        robot::nombre_modelo(),
        dos(
            "En tu PC irían bien: para crear,",
            "Your PC can run: for writing,"
        ),
        uno(ia_local::UsoIa::Crear),
        dos("para programar,", "for coding,"),
        uno(ia_local::UsoIa::Programar)
    )
}

pub fn responder(t: Tema) -> Result<String, String> {
    let hw = ia_local::detectar_hardware_ia();
    Ok(match t {
        Tema::Procesador => format!("{}.", procesador()),
        Tema::Grafica => format!("{}.", grafica(&hw)),
        Tema::Memoria => format!("{}.", memoria()),
        Tema::Disco => format!("{} {}.", dos("Espacio libre:", "Free space:"), discos()),
        Tema::Temperatura => format!(
            "{} {}.",
            dos("Temperaturas:", "Temperatures:"),
            temperaturas()
        ),
        Tema::Pantallas => format!("{}.", pantallas()),
        Tema::Sistema => format!("{}.", sistema()),
        Tema::Modelo => modelo(&hw),
        Tema::Volumen => format!(
            "{} {} %.",
            dos("Hablo al", "I speak at"),
            robot::volumen(None)?
        ),
        Tema::Todo => format!(
            "{}. {}. {}. {}.",
            procesador(),
            grafica(&hw),
            memoria(),
            sistema()
        ),
    })
}

/// Una línea para la personalidad, sin datos que cambien cada segundo.
pub fn resumen() -> String {
    let hw = ia_local::detectar_hardware_ia();
    format!(
        "{}; {} {}; {} {}; {}",
        procesador(),
        hw.gpu_nombre,
        gb(hw.vram_total_mb),
        gb(hw.ram_total_mb),
        dos("de RAM", "of RAM"),
        sistema()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sabe_de_que_se_le_pregunta() {
        for (f, t) in [
            ("que hardware tengo", Some(Tema::Todo)),
            ("cuanta ram tengo?", Some(Tema::Memoria)),
            ("que modelo usas", Some(Tema::Modelo)),
            ("que modelo de grafica tengo", Some(Tema::Grafica)),
            ("a que temperatura esta el pc", Some(Tema::Temperatura)),
            ("cuanto espacio queda en el disco", Some(Tema::Disco)),
            ("me encanta mi pc", None),
            ("que tal estas", None),
        ] {
            assert_eq!(tema(f), t, "{f}");
        }
    }

    #[test]
    fn acorta_el_nombre_del_procesador() {
        assert_eq!(
            nombre_corto("12th Gen Intel(R) Core(TM) i5-12400F"),
            "Intel Core i5-12400F"
        );
        assert_eq!(
            nombre_corto("AMD Ryzen 7 5800X 8-Core Processor"),
            "AMD Ryzen 7 5800X 8-Core"
        );
    }
}
