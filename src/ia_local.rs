//! Catálogo y gestor de IA local (motores, modelos `.gguf`), compatibilidad RAM/VRAM,
//! descargas reanudables con HTTP `Range` + SHA-256, lanzadores comunitarios y ganchos MCP.

use crate::idioma::dos;
use crate::{rutas, sha256};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const CATALOGO_IA_EMBEBIDO: &str = include_str!("../assets/ia_local.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoRecursoIa {
    Motor,
    Modelo,
}

impl TipoRecursoIa {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Motor => "Motor / Runtime",
            Self::Modelo => "Modelo .gguf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecursoIa {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoRecursoIa,
    pub descripcion: String,
    pub autor: String,
    pub licencia: Option<String>,
    pub url: String,
    pub archivo: Option<String>,
    pub descarga_url: Option<String>,
    pub sha256: Option<String>,
    pub cuantizacion: Option<String>,
    pub tamano_mb: u64,
    pub ram_min_gb: f32,
    pub vram_rec_gb: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareIa {
    pub ram_total_mb: u64,
    pub vram_total_mb: u64,
    pub gpu_nombre: String,
}

impl HardwareIa {
    pub fn ram_gb(&self) -> f32 {
        self.ram_total_mb as f32 / 1024.0
    }

    pub fn vram_gb(&self) -> f32 {
        self.vram_total_mb as f32 / 1024.0
    }

    pub fn resumen(&self) -> String {
        if self.vram_total_mb > 0 {
            format!(
                "RAM: {:.1} GB · VRAM: {:.1} GB ({})",
                self.ram_gb(),
                self.vram_gb(),
                self.gpu_nombre
            )
        } else {
            format!("RAM: {:.1} GB · GPU dedicada no detectada", self.ram_gb())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilidadIa {
    FluidoGpu,
    VramJusta,
    SoloCpu,
    /// No llega a la memoria mínima: se colgaría o iría a tirones.
    NoCompatible,
}

impl CompatibilidadIa {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::FluidoGpu => dos("Fluido en GPU", "Smooth on GPU"),
            Self::VramJusta => dos("VRAM justa", "Tight VRAM"),
            Self::SoloCpu => dos("Solo CPU · lento", "CPU only · slow"),
            Self::NoCompatible => dos("No compatible", "Not compatible"),
        }
    }
}

/// Para qué quiere la IA quien usa Gea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsoIa {
    Traducir,
    Crear,
    Programar,
}

impl UsoIa {
    pub const TODOS: [Self; 3] = [Self::Traducir, Self::Crear, Self::Programar];

    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Traducir => dos("Traducir temas (ligera)", "Translate themes (light)"),
            Self::Crear => dos("Crear textos y temas", "Create text and themes"),
            Self::Programar => dos("Editar configuraciones y código", "Edit configs and code"),
        }
    }

    /// Modelos del catálogo de mejor a peor para este uso.
    fn preferidos(self) -> &'static [&'static str] {
        match self {
            Self::Traducir => &[
                "qwen2-5-3b-q4km",
                "qwen2-5-1-5b-q4km-movil",
                "qwen2-5-0-5b-q4km-movil",
            ],
            Self::Crear => &[
                "qwen2-5-7b-q4km",
                "qwen2-5-3b-q4km",
                "qwen2-5-1-5b-q4km-movil",
            ],
            Self::Programar => &[
                "qwen2-5-coder-7b-q4km",
                "qwen2-5-3b-q4km",
                "qwen2-5-1-5b-q4km-movil",
            ],
        }
    }
}

/// El mejor modelo para ese uso que vaya fluido en este equipo; si ninguno, el más ligero que
/// al menos funcione.
pub fn recomendar<'a>(
    hw: &HardwareIa,
    uso: UsoIa,
    catalogo: &'a [RecursoIa],
) -> Option<&'a RecursoIa> {
    let modelos: Vec<&RecursoIa> = uso
        .preferidos()
        .iter()
        .filter_map(|id| catalogo.iter().find(|r| r.id == *id))
        .collect();
    modelos
        .iter()
        .find(|r| evaluar_compatibilidad(hw, r) == CompatibilidadIa::FluidoGpu)
        .or_else(|| {
            modelos
                .iter()
                .rev()
                .find(|r| evaluar_compatibilidad(hw, r) != CompatibilidadIa::NoCompatible)
        })
        .copied()
}

/// Motor instalado capaz de abrir un `.gguf` suelto.
pub fn motor_instalado() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("llama-server").is_file()))
}

/// La IA arrancada desde Gea: su archivo y su proceso.
static EN_MARCHA: std::sync::Mutex<Option<(String, std::process::Child)>> =
    std::sync::Mutex::new(None);

/// Archivo del modelo en marcha, si lo hay y no se ha cerrado solo.
pub fn modelo_en_marcha() -> Option<String> {
    let mut m = EN_MARCHA.lock().ok()?;
    if m.as_mut()
        .is_some_and(|(_, p)| !matches!(p.try_wait(), Ok(None)))
    {
        *m = None;
    }
    m.as_ref().map(|(a, _)| a.clone())
}

/// Para la IA que arrancó Gea (nunca otra). También se llama al salir.
pub fn parar_modelo() {
    if let Some((_, mut p)) = EN_MARCHA.lock().ok().and_then(|mut m| m.take()) {
        let _ = p.kill();
        let _ = p.wait();
    }
}

/// Arranca `llama-server` con un modelo descargado, solo accesible desde este equipo.
pub fn arrancar_modelo(archivo: &str) -> Result<(), String> {
    if !motor_instalado() {
        return Err(dos(
            "Falta el motor: instala llama.cpp (paquete llama.cpp o AUR).",
            "Engine missing: install llama.cpp (llama.cpp package or AUR).",
        )
        .into());
    }
    let ruta = crate::rutas::dir_modelos().join(archivo);
    if !fs::symlink_metadata(&ruta).is_ok_and(|m| m.is_file()) {
        return Err(dos("Descarga primero el modelo.", "Download the model first.").into());
    }
    parar_modelo();
    let p = Command::new("llama-server")
        .args(["--host", "127.0.0.1", "--port", "8080", "-m"])
        .arg(&ruta)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Ok(mut m) = EN_MARCHA.lock() {
        *m = Some((archivo.to_string(), p));
    }
    Ok(())
}

/// Evalúa de forma pura si un recurso IA encaja en la RAM y VRAM detectadas.
pub fn evaluar_compatibilidad(hw: &HardwareIa, r: &RecursoIa) -> CompatibilidadIa {
    // Los equipos de «8 GB» informan de algo menos: la gráfica integrada y el sistema reservan.
    if hw.ram_total_mb > 0 && hw.ram_gb() < r.ram_min_gb * 0.9 {
        return CompatibilidadIa::NoCompatible;
    }
    if r.vram_rec_gb <= 0.1 {
        return if hw.vram_total_mb > 0 {
            CompatibilidadIa::FluidoGpu
        } else {
            CompatibilidadIa::SoloCpu
        };
    }
    let vram = hw.vram_gb();
    if vram >= r.vram_rec_gb * 1.15 {
        CompatibilidadIa::FluidoGpu
    } else if vram >= r.vram_rec_gb * 0.75 {
        CompatibilidadIa::VramJusta
    } else {
        CompatibilidadIa::SoloCpu
    }
}

/// Parsea `MemTotal:` de `/proc/meminfo` devolviendo megabytes.
pub fn parsear_meminfo_mb(contenido: &str) -> u64 {
    for linea in contenido.lines() {
        if let Some(resto) = linea.strip_prefix("MemTotal:") {
            if let Some(kb) = resto
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
            {
                return kb / 1024;
            }
        }
    }
    0
}

/// Detecta RAM total y VRAM local (NVIDIA vía `nvidia-smi`, AMD vía `sysfs`, o solo CPU).
pub fn detectar_hardware_ia() -> HardwareIa {
    let ram_total_mb = fs::read_to_string("/proc/meminfo")
        .map(|s| parsear_meminfo_mb(&s))
        .unwrap_or(0);

    // 1. NVIDIA (`nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits`).
    if let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some(primera) = txt.lines().next() {
                let mut partes = primera.split(',').map(str::trim);
                let nombre = partes.next().unwrap_or("NVIDIA").to_string();
                if let Some(vram) = partes.next().and_then(|v| v.parse::<u64>().ok()) {
                    return HardwareIa {
                        ram_total_mb,
                        vram_total_mb: vram,
                        gpu_nombre: nombre,
                    };
                }
            }
        }
    }

    // 2. AMD (`sysfs`: `/sys/class/drm/card*/device/mem_info_vram_total` en bytes).
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        let mut mejor_vram = 0u64;
        for e in rd.flatten() {
            let nombre = e.file_name().to_string_lossy().into_owned();
            if !nombre.starts_with("card") || nombre.contains('-') {
                continue;
            }
            let ruta = e.path().join("device/mem_info_vram_total");
            if let Ok(s) = fs::read_to_string(&ruta) {
                if let Ok(bytes) = s.trim().parse::<u64>() {
                    mejor_vram = mejor_vram.max(bytes / (1024 * 1024));
                }
            }
        }
        if mejor_vram > 0 {
            return HardwareIa {
                ram_total_mb,
                vram_total_mb: mejor_vram,
                gpu_nombre: "AMD GPU".to_string(),
            };
        }
    }

    HardwareIa {
        ram_total_mb,
        vram_total_mb: 0,
        gpu_nombre: "CPU".to_string(),
    }
}

/// Carga el catálogo curado de IA local embebido en el binario.
pub fn catalogo_curado() -> Vec<RecursoIa> {
    serde_json::from_str(CATALOGO_IA_EMBEBIDO).unwrap_or_default()
}

/// Filtra recursos por tipo opcional, licencia declarada y texto de búsqueda.
pub fn filtrar_recursos(
    recursos: &[RecursoIa],
    tipo: Option<TipoRecursoIa>,
    solo_con_licencia: bool,
    consulta: &str,
) -> Vec<RecursoIa> {
    let q = consulta.trim().to_ascii_lowercase();
    recursos
        .iter()
        .filter(|r| tipo.is_none_or(|t| r.tipo == t))
        .filter(|r| {
            !solo_con_licencia || r.licencia.as_deref().is_some_and(|l| !l.trim().is_empty())
        })
        .filter(|r| {
            q.is_empty()
                || r.nombre.to_ascii_lowercase().contains(&q)
                || r.descripcion.to_ascii_lowercase().contains(&q)
                || r.autor.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

/// Valida que un nombre de archivo de modelo sea seguro (sin path traversal).
pub fn nombre_archivo_seguro(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre != "."
        && nombre != ".."
        && !nombre.starts_with('.')
        && !nombre.contains(['/', '\\', '\0', '\n', '\r'])
}

/// Búsqueda opcional de modelos `.gguf` en Hugging Face usando su API pública.
pub fn buscar_huggingface_gguf(consulta: &str) -> Result<Vec<RecursoIa>, String> {
    let q = consulta.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let codificado: String = q
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "%20".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let url = format!(
        "https://huggingface.co/api/models?search={codificado}%20gguf&filter=gguf&sort=downloads&direction=-1&limit=12"
    );
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "10", &url])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Hugging Face no respondió ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("respuesta de Hugging Face inválida: {e}"))?;
    let Some(arr) = val.as_array() else {
        return Ok(Vec::new());
    };
    let mut salida = Vec::new();
    for item in arr {
        let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let lic = item
            .get("cardData")
            .and_then(|c| c.get("license"))
            .and_then(|l| l.as_str())
            .map(String::from)
            .or_else(|| {
                item.get("tags")
                    .and_then(|t| t.as_array())
                    .and_then(|tags| {
                        tags.iter()
                            .filter_map(|t| t.as_str())
                            .find_map(|s| s.strip_prefix("license:"))
                            .map(String::from)
                    })
            });
        let autor = id.split('/').next().unwrap_or("hf").to_string();
        salida.push(RecursoIa {
            id: id.replace('/', "-"),
            nombre: id.to_string(),
            tipo: TipoRecursoIa::Modelo,
            descripcion:
                "Modelo GGUF encontrado en Hugging Face. Abre la ficha para elegir cuantización."
                    .into(),
            autor,
            licencia: lic,
            url: format!("https://huggingface.co/{id}"),
            archivo: None,
            descarga_url: None,
            sha256: None,
            cuantizacion: Some("GGUF".into()),
            tamano_mb: 0,
            ram_min_gb: 4.0,
            vram_rec_gb: 4.0,
        });
    }
    Ok(salida)
}

/// Descarga un archivo a `dir_destino/<archivo>` usando `.part` con reanudación HTTP `Range`
/// (`curl -C -`) y verificación SHA-256 opcional. Respeta `cancelar` para pausar limpiamente.
pub fn descargar_modelo_reanudable(
    url: &str,
    archivo: &str,
    dir_destino: &Path,
    sha256_esperado: Option<&str>,
    cancelar: Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    if !url.starts_with("https://") {
        return Err("solo se permiten descargas HTTPS".into());
    }
    if !nombre_archivo_seguro(archivo) {
        return Err(format!("nombre de archivo inválido: {archivo}"));
    }
    if fs::symlink_metadata(dir_destino).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("la carpeta de modelos no puede ser un enlace simbólico".into());
    }
    fs::create_dir_all(dir_destino)
        .map_err(|e| format!("no se pudo crear carpeta de modelos: {e}"))?;
    let final_path = dir_destino.join(archivo);
    let part_path = dir_destino.join(format!("{archivo}.part"));
    if fs::symlink_metadata(&final_path).is_ok_and(|m| m.file_type().is_symlink())
        || fs::symlink_metadata(&part_path).is_ok_and(|m| m.file_type().is_symlink())
    {
        return Err("el destino del modelo no puede ser un enlace simbólico".into());
    }

    let mut hijo = Command::new("curl")
        .args([
            "-fSL",
            "-C",
            "-",
            "--connect-timeout",
            "15",
            "-o",
            &part_path.to_string_lossy(),
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("no se pudo iniciar curl: {e}"))?;

    loop {
        if cancelar.load(Ordering::Relaxed) {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return Err("Descarga pausada (se conserva .part para reanudar).".into());
        }
        match hijo.try_wait() {
            Ok(Some(st)) if st.success() => break,
            Ok(Some(st)) => {
                return Err(format!("descarga interrumpida (código {:?})", st.code()));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(e) => return Err(format!("error esperando descarga: {e}")),
        }
    }

    if let Some(esperado) = sha256_esperado {
        let calculado = sha256::sha256_archivo(&part_path)
            .map_err(|e| format!("no se pudo calcular SHA-256: {e}"))?;
        if !calculado.eq_ignore_ascii_case(esperado.trim()) {
            let _ = fs::remove_file(&part_path);
            return Err(format!(
                "SHA-256 no coincide (esperado {esperado}, obtenido {calculado})"
            ));
        }
    }

    fs::rename(&part_path, &final_path)
        .map_err(|e| format!("no se pudo finalizar el archivo del modelo: {e}"))?;
    Ok(final_path)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeloLocal {
    pub nombre: String,
    pub ruta: PathBuf,
    pub bytes: u64,
    pub parcial: bool,
}

/// Lista los modelos descargados y descargas `.part` en `$XDG_DATA_HOME/gea/models/`.
pub fn listar_modelos_locales(dir: &Path) -> Vec<ModeloLocal> {
    let mut salida = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return salida;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let nombre = e.file_name().to_string_lossy().into_owned();
        if !nombre_archivo_seguro(&nombre) {
            continue;
        }
        salida.push(ModeloLocal {
            parcial: nombre.ends_with(".part"),
            nombre,
            ruta: p,
            bytes: meta.len(),
        });
    }
    salida.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    salida
}

/// Espacio total ocupado (en bytes) en la carpeta de modelos.
pub fn espacio_ocupado_bytes(dir: &Path) -> u64 {
    listar_modelos_locales(dir).iter().map(|m| m.bytes).sum()
}

pub fn eliminar_modelo_local(dir: &Path, nombre: &str) -> Result<(), String> {
    if !nombre_archivo_seguro(nombre) {
        return Err(format!("nombre de modelo inválido: {nombre}"));
    }
    let ruta = dir.join(nombre);
    let meta = fs::symlink_metadata(&ruta).map_err(|e| format!("no existe el archivo: {e}"))?;
    if !meta.is_file() {
        return Err("solo se pueden eliminar archivos regulares de modelo".into());
    }
    fs::remove_file(&ruta).map_err(|e| format!("no se pudo eliminar: {e}"))
}

pub fn formatear_tamano(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = MB * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.2} GB", bytes as f64 / GB)
    } else if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

/// Envía una consulta rápida de prueba a un servidor local compatible con Ollama o llama-server.
pub fn probar_asistente_local(prompt: &str) -> Result<String, String> {
    let limpio = prompt.trim();
    if limpio.is_empty() {
        return Err("Escribe un mensaje para probar el asistente local.".into());
    }
    let payload = serde_json::json!({
        "messages": [{"role": "user", "content": limpio}],
        "max_tokens": 120,
        "stream": false
    });
    let mut ruta_tmp =
        std::env::temp_dir().join(format!("gea-ia-probe-{}.json", std::process::id()));
    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&ruta_tmp)
        .map_err(|e| format!("error creando payload temporal: {e}"))?;
    f.write_all(payload.to_string().as_bytes())
        .map_err(|e| format!("error escribiendo payload temporal: {e}"))?;
    drop(f);

    let mut ultimo_err = String::new();
    for (nombre, url) in [
        ("llama-server", "http://127.0.0.1:8080/v1/chat/completions"),
        ("Ollama", "http://127.0.0.1:11434/v1/chat/completions"),
    ] {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "-H",
                "Content-Type: application/json",
                "-d",
                &format!("@{}", ruta_tmp.display()),
                url,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let _ = fs::remove_file(&ruta_tmp);
                let v: serde_json::Value = serde_json::from_slice(&o.stdout)
                    .map_err(|e| format!("respuesta inválida de {nombre}: {e}"))?;
                if let Some(txt) = v["choices"][0]["message"]["content"].as_str() {
                    return Ok(format!("[{nombre}] {}", txt.trim()));
                }
                return Ok(format!("[{nombre}] Respuesta recibida."));
            }
            Ok(o) => {
                ultimo_err = format!("{nombre}: {}", String::from_utf8_lossy(&o.stderr).trim());
            }
            Err(e) => {
                ultimo_err = format!("{nombre}: {e}");
            }
        }
    }
    let _ = fs::remove_file(&mut ruta_tmp);
    Err(format!(
        "No se detectó un servidor local activo en :8080 (llama-server) ni :11434 (Ollama). {ultimo_err}"
    ))
}

/// Lanzadores comunitarios de juegos/apps gestionables en Biblioteca.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanzadorComunitario {
    pub id: String,
    pub nombre: String,
    pub descripcion: String,
    pub licencia: String,
    pub flatpak_id: Option<String>,
    pub url: String,
}

pub fn lanzadores_curados() -> Vec<LanzadorComunitario> {
    vec![
        LanzadorComunitario {
            id: "an-anime-game-launcher".into(),
            nombre: "An Anime Game Launcher".into(),
            descripcion: "Lanzador comunitario de código abierto en GTK4/Rust para gestión de actualizaciones y Wine/Proton.".into(),
            licencia: "GPL-3.0".into(),
            flatpak_id: Some("moe.launcher.an-anime-game-launcher".into()),
            url: "https://github.com/an-anime-team/an-anime-game-launcher".into(),
        },
        LanzadorComunitario {
            id: "honkers-launcher".into(),
            nombre: "Honkers Launcher".into(),
            descripcion: "Lanzador modular GTK4/Rust mantenido por la comunidad para Linux.".into(),
            licencia: "GPL-3.0".into(),
            flatpak_id: Some("moe.launcher.the-honkers-railway-launcher".into()),
            url: "https://github.com/an-anime-team/the-honkers-railway-launcher".into(),
        },
        LanzadorComunitario {
            id: "sleepy-launcher".into(),
            nombre: "Sleepy Launcher".into(),
            descripcion: "Lanzador ligero y multiplataforma con integración Wayland/Linux.".into(),
            licencia: "GPL-3.0".into(),
            flatpak_id: Some("moe.launcher.sleepy-launcher".into()),
            url: "https://github.com/an-anime-team/sleepy-launcher".into(),
        },
    ]
}

/// Capa modular de ganchos de asistente local / MCP (sin dependencias externas pesadas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HerramientaMcp {
    pub nombre: String,
    pub descripcion: String,
    pub solo_lectura: bool,
}

/// Devuelve el manifiesto de herramientas internas de Gea compatibles con enfoque MCP.
pub fn herramientas_mcp_gea() -> Vec<HerramientaMcp> {
    vec![
        HerramientaMcp {
            nombre: "gea.estado_escritorio".into(),
            descripcion:
                "Devuelve compositor activo, perfiles guardados y duración de auto-rollback.".into(),
            solo_lectura: true,
        },
        HerramientaMcp {
            nombre: "gea.listar_modelos_ia".into(),
            descripcion: "Lista modelos locales GGUF y espacio ocupado en disco.".into(),
            solo_lectura: true,
        },
        HerramientaMcp {
            nombre: "gea.info_hardware".into(),
            descripcion: "Devuelve RAM/VRAM detectadas y compatibilidad recomendada.".into(),
            solo_lectura: true,
        },
        HerramientaMcp {
            nombre: "gea.vista_previa_en_vivo".into(),
            descripcion: "Aplica un ajuste visual temporal con guardián de auto-rollback.".into(),
            solo_lectura: false,
        },
    ]
}

/// Ejecuta un comando interno seguro del registro MCP devolviendo JSON.
pub fn ejecutar_hook_mcp(nombre: &str) -> Result<serde_json::Value, String> {
    match nombre {
        "gea.estado_escritorio" => Ok(serde_json::json!({
            "compositor": crate::preview::CompositorIpc::detectar_actual().nombre(),
            "rollback_segundos": crate::sistema::cargar().rollback_segundos,
            "proteger_hardware": crate::sistema::cargar().proteger_hardware,
        })),
        "gea.listar_modelos_ia" => {
            let dir = rutas::dir_modelos();
            let modelos = listar_modelos_locales(&dir);
            Ok(serde_json::json!({
                "directorio": dir.to_string_lossy(),
                "total_bytes": espacio_ocupado_bytes(&dir),
                "modelos": modelos.into_iter().map(|m| serde_json::json!({
                    "nombre": m.nombre,
                    "bytes": m.bytes,
                    "parcial": m.parcial,
                })).collect::<Vec<_>>(),
            }))
        }
        "gea.info_hardware" => {
            let hw = detectar_hardware_ia();
            Ok(serde_json::json!({
                "ram_total_mb": hw.ram_total_mb,
                "vram_total_mb": hw.vram_total_mb,
                "gpu_nombre": hw.gpu_nombre,
            }))
        }
        otro => Err(format!("herramienta MCP no reconocida: {otro}")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir_tmp(n: &str) -> PathBuf {
        let sello = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("gea-ia-{n}-{sello}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn catalogo_curado_separa_motores_y_modelos_con_licencia() {
        let cat = catalogo_curado();
        assert!(!cat.is_empty());
        let motores = filtrar_recursos(&cat, Some(TipoRecursoIa::Motor), true, "");
        let modelos = filtrar_recursos(&cat, Some(TipoRecursoIa::Modelo), true, "");
        assert!(motores.iter().any(|m| m.id == "ollama"));
        assert!(motores.iter().any(|m| m.id == "llama-cpp"));
        assert!(modelos
            .iter()
            .any(|m| m.cuantizacion.as_deref() == Some("Q4_K_M")));
        assert!(modelos.iter().any(|m| m.id == "qwen2-5-0-5b-q4km-movil"));
        assert!(modelos.iter().any(|m| m.id == "smollm2-360m-q4km-movil"));
        assert!(modelos.iter().any(|m| m.id == "llama3-2-1b-q4km-movil"));
    }

    #[test]
    fn evalua_compatibilidad_ram_vram_correctamente() {
        let r = RecursoIa {
            id: "m".into(),
            nombre: "Modelo".into(),
            tipo: TipoRecursoIa::Modelo,
            descripcion: String::new(),
            autor: "a".into(),
            licencia: Some("MIT".into()),
            url: "https://example.com".into(),
            archivo: None,
            descarga_url: None,
            sha256: None,
            cuantizacion: Some("Q4_K_M".into()),
            tamano_mb: 4000,
            ram_min_gb: 8.0,
            vram_rec_gb: 6.0,
        };
        let gpu_alta = HardwareIa {
            ram_total_mb: 32768,
            vram_total_mb: 12288,
            gpu_nombre: "RTX".into(),
        };
        let gpu_justa = HardwareIa {
            ram_total_mb: 16384,
            vram_total_mb: 5120,
            gpu_nombre: "RX".into(),
        };
        let solo_cpu = HardwareIa {
            ram_total_mb: 16384,
            vram_total_mb: 0,
            gpu_nombre: "CPU".into(),
        };
        assert_eq!(
            evaluar_compatibilidad(&gpu_alta, &r),
            CompatibilidadIa::FluidoGpu
        );
        assert_eq!(
            evaluar_compatibilidad(&gpu_justa, &r),
            CompatibilidadIa::VramJusta
        );
        assert_eq!(
            evaluar_compatibilidad(&solo_cpu, &r),
            CompatibilidadIa::SoloCpu
        );
    }

    #[test]
    fn parsea_meminfo_y_gestiona_modelos_locales_sin_traversal() {
        let mb = parsear_meminfo_mb("MemTotal:       16384000 kB\nMemFree: 1000 kB\n");
        assert_eq!(mb, 16000);
        let d = dir_tmp("locales");
        fs::write(d.join("a.gguf"), vec![0u8; 2048]).unwrap();
        fs::write(d.join("b.gguf.part"), vec![0u8; 1024]).unwrap();
        let lista = listar_modelos_locales(&d);
        assert_eq!(lista.len(), 2);
        assert_eq!(espacio_ocupado_bytes(&d), 3072);
        assert!(eliminar_modelo_local(&d, "../etc/passwd").is_err());
        eliminar_modelo_local(&d, "b.gguf.part").unwrap();
        assert_eq!(listar_modelos_locales(&d).len(), 1);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn hooks_mcp_y_lanzadores_estan_disponibles() {
        assert!(herramientas_mcp_gea().len() >= 3);
        let hw = ejecutar_hook_mcp("gea.info_hardware").unwrap();
        assert!(hw.get("ram_total_mb").is_some());
        assert!(ejecutar_hook_mcp("gea.inexistente").is_err());
        assert!(lanzadores_curados().len() >= 3);
    }

    #[test]
    fn recomienda_segun_el_equipo_y_avisa_si_no_puede() {
        let hw = |ram: u64, vram: u64| HardwareIa {
            ram_total_mb: ram * 1024,
            vram_total_mb: vram * 1024,
            gpu_nombre: String::new(),
        };
        let c = catalogo_curado();
        let id = |h: &HardwareIa, u| recomendar(h, u, &c).map(|r| r.id.clone());
        assert_eq!(
            id(&hw(32, 12), UsoIa::Programar).as_deref(),
            Some("qwen2-5-coder-7b-q4km")
        );
        assert_eq!(
            id(&hw(4, 0), UsoIa::Crear).as_deref(),
            Some("qwen2-5-1-5b-q4km-movil")
        );
        assert_eq!(id(&hw(1, 0), UsoIa::Crear), None);
        let grande = c.iter().find(|r| r.id == "qwen2-5-7b-q4km").unwrap();
        assert_eq!(
            evaluar_compatibilidad(&hw(4, 0), grande),
            CompatibilidadIa::NoCompatible
        );
    }
}
