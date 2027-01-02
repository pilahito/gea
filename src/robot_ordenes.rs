//! Órdenes sencillas para la mascota: abrir programas, vídeos, música, notas y la lista de la
//! compra. Las entiende este código, nunca la IA: lo que ella escriba no ejecuta nada.

use crate::{escritorio, idioma::dos};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq)]
pub enum Orden {
    /// Vacío = la portada.
    YouTube(String),
    Spotify(String),
    BuscarEnInternet(String),
    Abrir(String),
    ListaPreparar(Vec<String>),
    ListaAnadir(Vec<String>),
    ListaQuitar(Vec<String>),
    ListaVaciar,
    ListaLeer,
    Nota(String),
    Hora,
    /// 0 = hoy, 1 = mañana.
    Tiempo(usize),
    Ciudad(String),
    Recordar(String),
    QueRecuerdas,
    Olvidar(String),
    /// Frase nueva y la orden conocida que hará.
    Aprender(String, String),
    Actualizar,
    CrearCarpeta(String),
    CrearDocumento(String),
    /// Cambio del volumen de la voz; `None` = callarse.
    Voz(Option<i16>),
    /// «velocidad», «tono» o «hablante» (0 = la siguiente voz; 1, 2… = esa).
    Estilo(&'static str, i16),
    Equipo(crate::robot_equipo::Tema),
    Vigilia(crate::robot_vigilia::Vigilia),
    Nombre(String),
    NombreActual,
    PerfilVoz(crate::robot::PerfilVoz),
    Voces,
    SeleccionarVoz(String),
    ModeloVoz(String),
    Ayuda,
    Recordatorio(crate::robot_recordatorios::Recordatorio),
    Fecha,
    Encendido,
}

fn llano(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Una palabra tal como se escribió y sin mayúsculas ni tildes, para comparar.
type Palabra = (String, String);

const ABRIR: &[&str] = &[
    "abre", "abreme", "abra", "abrame", "abrir", "abras", "inicia", "lanza", "ejecuta", "open",
];
const PONER: &[&str] = &[
    "pon",
    "ponme",
    "poner",
    "pongas",
    "reproduce",
    "reproduceme",
    "play",
];
const BUSCAR: &[&str] = &["busca", "buscame", "buscar", "search"];
const ANADIR: &[&str] = &[
    "anade", "anademe", "añade", "añademe", "añadir", "agrega", "agregame", "agregar", "apunta",
    "apuntame", "anota", "anotame", "mete", "suma", "add",
];
const QUITAR: &[&str] = &[
    "quita", "quitame", "quitar", "elimina", "eliminar", "borra", "borrame", "borrar", "tacha",
    "remove",
];
const VACIAR: &[&str] = &["vacia", "vaciar", "limpia", "limpiar", "clear"];
const PREPARAR: &[&str] = &[
    "prepara",
    "preparame",
    "preparar",
    "prepares",
    "haz",
    "hazme",
    "crea",
    "creame",
    "crear",
    "escribe",
    "escribeme",
];
/// No aportan nada al principio ni al final de lo que se pide.
const RELLENO: &[&str] = &[
    "oye",
    "hola",
    "robot",
    "por",
    "favor",
    "porfa",
    "puedes",
    "podrias",
    "quiero",
    "que",
    "me",
    "un",
    "una",
    "unos",
    "unas",
    "el",
    "la",
    "los",
    "las",
    "video",
    "videos",
    "cancion",
    "canciones",
    "musica",
    "de",
    "del",
    "en",
    "a",
    "al",
    "y",
    "con",
    "mi",
    "mis",
    "please",
    "the",
    "app",
    "aplicacion",
    "programa",
    "ver",
    "escuchar",
];

fn es(p: &Palabra, l: &[&str]) -> bool {
    l.contains(&p.1.as_str())
}

fn recortar(mut v: &[Palabra]) -> String {
    while v.first().is_some_and(|p| es(p, RELLENO)) {
        v = &v[1..];
    }
    while v.last().is_some_and(|p| es(p, RELLENO)) {
        v = &v[..v.len() - 1];
    }
    v.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" ")
}

/// Artículos de una enumeración: «leche, pan y huevos».
fn articulos(v: &[Palabra]) -> Vec<String> {
    let mut r = Vec::new();
    let mut actual: Vec<Palabra> = Vec::new();
    let mut cerrar = |a: &mut Vec<Palabra>| {
        let t = recortar(a);
        if !t.is_empty() && !r.iter().any(|x: &String| llano(x) == llano(&t)) {
            r.push(t);
        }
        a.clear();
    };
    for p in v {
        if matches!(p.1.as_str(), "y" | "e" | "," | ":") {
            cerrar(&mut actual);
        } else {
            actual.push(p.clone());
        }
    }
    cerrar(&mut actual);
    r
}

fn frase(texto: &str) -> String {
    llano(texto)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Como `entender`, pero antes mira las frases que le ha enseñado el usuario.
pub fn entender_con(
    texto: &str,
    atajos: &std::collections::BTreeMap<String, String>,
) -> Option<Orden> {
    entender(atajos.get(&frase(texto)).map_or(texto, String::as_str))
}

/// Lo que va detrás de un comienzo, con sus mayúsculas y tildes.
fn tras<'a>(texto: &'a str, comienzos: &[&str]) -> Option<&'a str> {
    let t = texto.trim_start_matches(|c: char| !c.is_alphanumeric());
    comienzos.iter().find_map(|c| {
        let n = c.chars().count();
        let corte = t.char_indices().nth(n).map_or(t.len(), |(i, _)| i);
        (llano(&t[..corte]) == *c).then(|| {
            t[corte..].trim_matches(|x: char| x.is_whitespace() || ".!?:,«»\"".contains(x))
        })
    })
}

/// Tiempo, memoria y frases enseñadas.
fn extra(texto: &str) -> Option<Orden> {
    let f = frase(texto);
    if let Some(r) = tras(texto, &["cuando te diga ", "si te digo ", "when i say "]) {
        // «cuando te diga modo juego, abre Fortnite».
        for (i, _) in r.match_indices([' ', ',']) {
            let (a, b) = (frase(&r[..i]), r[i + 1..].trim());
            if !a.is_empty() && entender(&a).is_none() && entender(b).is_some() {
                return Some(Orden::Aprender(a, b.to_string()));
            }
        }
        return None;
    }
    if let Some(r) = tras(
        texto,
        &["recuerda que ", "acuerdate de que ", "remember that "],
    ) {
        return (!r.is_empty()).then(|| Orden::Recordar(r.into()));
    }
    if ["que recuerdas", "que sabes de mi", "what do you remember"]
        .iter()
        .any(|p| f.starts_with(p))
    {
        return Some(Orden::QueRecuerdas);
    }
    if f == "olvidalo todo" || f == "olvida todo" || f == "forget everything" {
        return Some(Orden::Olvidar(String::new()));
    }
    if let Some(r) = tras(
        texto,
        &["olvida que ", "olvida lo de ", "olvida ", "forget "],
    ) {
        return (!r.is_empty()).then(|| Orden::Olvidar(r.into()));
    }
    if let Some(r) = tras(
        texto,
        &["mi ciudad es ", "vivo en ", "my city is ", "i live in "],
    ) {
        return (!r.is_empty()).then(|| Orden::Ciudad(r.into()));
    }
    let p: Vec<&str> = f.split(' ').collect();
    let hay = |l: &[&str]| p.iter().any(|x| l.contains(x));
    let parte = [
        "que tiempo hace",
        "que tiempo va",
        "que tiempo hara",
        "tiempo de hoy",
        "tiempo hoy",
        "tiempo para hoy",
        "tiempo de mañana",
        "tiempo mañana",
        "tiempo para mañana",
        "el tiempo en",
        "va a llover",
        "llovera",
        "llueve",
        "que temperatura hace",
        "hace frio fuera",
        "hace calor fuera",
        "pronostico",
        "prevision del tiempo",
        "weather",
        "is it raining",
    ]
    .iter()
    .any(|x| f.contains(x));
    if parte || f == "tiempo" || f == "el tiempo" {
        return Some(Orden::Tiempo(usize::from(hay(&["mañana", "tomorrow"]))));
    }
    None
}

/// Qué se pide, si es una de las órdenes conocidas. Lo demás es charla.
pub fn entender(texto: &str) -> Option<Orden> {
    recordatorios(texto)
        .or_else(|| personalizacion(texto))
        .or_else(|| extra(texto))
        .or_else(|| orden(texto))
        .or_else(|| crate::robot_equipo::tema(&llano(texto)).map(Orden::Equipo))
}

/// Las frases de agenda son directas, con unidades explícitas. No se
/// transforma el contenido del aviso en otra orden del robot.
fn recordatorios(texto: &str) -> Option<Orden> {
    use crate::robot_recordatorios::Recordatorio as R;
    let f = frase(texto);
    let r = match f.as_str() {
        "mis recordatorios"
        | "que recordatorios tengo"
        | "lista de recordatorios"
        | "mis temporizadores"
        | "muestra recordatorios" => R::Listar,
        "pomodoro" | "inicia pomodoro" | "pon un pomodoro" => R::Crear {
            segundos: 25 * 60,
            texto: dos(
                "Pomodoro terminado. Descansa un poco.",
                "Pomodoro complete. Take a break.",
            )
            .into(),
        },
        "descanso de pomodoro" | "inicia descanso de pomodoro" => R::Crear {
            segundos: 5 * 60,
            texto: dos("Descanso terminado.", "Break complete.").into(),
        },
        "ayuda recordatorios" | "como pongo un recordatorio" | "como creo un recordatorio" => {
            R::Uso
        }
        "que fecha es" | "que dia es hoy" | "dime la fecha" => return Some(Orden::Fecha),
        "cuanto tiempo lleva encendido el pc"
        | "cuanto lleva encendido el ordenador"
        | "tiempo encendido del pc" => return Some(Orden::Encendido),
        _ => {
            if let Some(id) = tras(
                texto,
                &[
                    "cancela recordatorio ",
                    "cancela el recordatorio ",
                    "cancela temporizador ",
                ],
            ) {
                if id.len() != 6 || !id.bytes().all(|b| b.is_ascii_digit()) {
                    return Some(Orden::Recordatorio(R::Uso));
                }
                return Some(Orden::Recordatorio(R::Cancelar(id.into())));
            }
            let (resto, es_timer) = if let Some(r) = tras(
                texto,
                &["recuerdame en ", "avisame en ", "pon un recordatorio en "],
            ) {
                (r, false)
            } else {
                let r = tras(
                    texto,
                    &[
                        "pon un temporizador de ",
                        "temporizador de ",
                        "temporizador ",
                    ],
                )?;
                (r, true)
            };
            let (n, resto) = resto.split_once(char::is_whitespace).unwrap_or((resto, ""));
            let resto = resto.trim_start();
            let (u, mensaje) = resto.split_once(char::is_whitespace).unwrap_or((resto, ""));
            let cantidad = n.parse::<u64>().ok();
            let unidad = Some(llano(u));
            let mult = match unidad.as_deref() {
                Some("segundo" | "segundos" | "s") => 1,
                Some("minuto" | "minutos" | "min") => 60,
                Some("hora" | "horas" | "h") => 3600,
                Some("dia" | "dias") => 86400,
                _ => return Some(Orden::Recordatorio(R::Uso)),
            };
            let Some(segundos) = cantidad
                .and_then(|n| n.checked_mul(mult))
                .filter(|n| (10..=604800).contains(n))
            else {
                return Some(Orden::Recordatorio(R::Uso));
            };
            let mensaje = mensaje.trim();
            let mensaje = mensaje.strip_prefix("para ").unwrap_or(mensaje);
            if mensaje.is_empty() && !es_timer {
                return Some(Orden::Recordatorio(R::Uso));
            }
            R::Crear {
                segundos,
                texto: if mensaje.is_empty() {
                    dos("El temporizador ha terminado.", "Timer finished.").into()
                } else {
                    mensaje.into()
                },
            }
        }
    };
    Some(Orden::Recordatorio(r))
}

/// Las acciones nuevas solo se activan con frases directas, no por una
/// mención dentro de una pregunta, una negación o una respuesta del modelo.
fn personalizacion(texto: &str) -> Option<Orden> {
    use crate::robot::PerfilVoz;
    use crate::robot_vigilia::Vigilia;
    let f = frase(texto);
    let f = f.strip_prefix("oye robot ").unwrap_or(&f);
    let f = f.strip_prefix("por favor ").unwrap_or(f);
    let f = f.strip_suffix(" por favor").unwrap_or(f);
    match f {
        "desactiva modo ahorro o suspension"
        | "desactiva la suspension"
        | "desactiva suspension"
        | "evita que el pc se suspenda"
        | "manten el ordenador despierto"
        | "manten el pc despierto"
        | "activa modo vigilia"
        | "keep the computer awake" => Some(Orden::Vigilia(Vigilia::Activar)),
        "vuelve a activar la suspension"
        | "activa la suspension"
        | "desactiva modo vigilia"
        | "quita modo vigilia"
        | "resume sleep" => Some(Orden::Vigilia(Vigilia::Desactivar)),
        "estado de la suspension" | "estado de vigilia" | "sleep status" => {
            Some(Orden::Vigilia(Vigilia::Estado))
        }
        "como te llamas" | "cual es tu nombre" | "what is your name" => Some(Orden::NombreActual),
        "pon una voz dulce"
        | "pon voz dulce"
        | "voz mas mona"
        | "pon una voz mas mona"
        | "pon voz mona"
        | "voz dulce" => Some(Orden::PerfilVoz(PerfilVoz::Dulce)),
        "pon voz tranquila" | "pon una voz tranquila" | "voz serena" => {
            Some(Orden::PerfilVoz(PerfilVoz::Serena))
        }
        "pon voz animada" | "pon una voz animada" => Some(Orden::PerfilVoz(PerfilVoz::Animada)),
        "pon voz natural" | "restaura voz natural" => Some(Orden::PerfilVoz(PerfilVoz::Natural)),
        "que voces tienes" | "lista de voces" | "muestra tus voces" => Some(Orden::Voces),
        "que puedes hacer" | "que ordenes entiendes" | "ayuda robot" | "what can you do" => {
            Some(Orden::Ayuda)
        }
        _ => tras(texto, &["usa el modelo de voz ", "elige el modelo de voz "])
            .filter(|s| !s.is_empty())
            .map(|s| Orden::ModeloVoz(s.into()))
            .or_else(|| {
                tras(
                    texto,
                    &["elige la voz ", "usa la voz ", "selecciona la voz "],
                )
                .filter(|s| !s.is_empty())
                .map(|s| Orden::SeleccionarVoz(s.into()))
                .or_else(|| {
                    tras(
                        texto,
                        &[
                            "llamate ",
                            "quiero que te llames ",
                            "cambia tu nombre a ",
                            "tu nombre sera ",
                            "call yourself ",
                        ],
                    )
                    .filter(|s| !s.is_empty())
                    .map(|s| Orden::Nombre(s.into()))
                })
            }),
    }
}

fn orden(texto: &str) -> Option<Orden> {
    let separado: String = texto
        .chars()
        .flat_map(|c| match c {
            ',' | ':' | ';' | '\n' => vec![' ', if c == ':' { ':' } else { ',' }, ' '],
            '¿' | '?' | '¡' | '!' | '"' | '«' | '»' => vec![' '],
            c => vec![c],
        })
        .collect();
    let todas: Vec<Palabra> = separado
        .split_whitespace()
        .map(|p| p.trim_end_matches('.'))
        .filter(|p| !p.is_empty())
        .map(|p| (p.to_string(), llano(p)))
        .collect();
    let tiene = |l: &[&str]| todas.iter().any(|p| es(p, l));
    let limpio = llano(texto);
    if limpio.contains("que hora") || limpio.contains("what time") {
        return Some(Orden::Hora);
    }
    // «¿Puedes actualizar el sistema?» sí; «¿cómo se actualiza…?» o «se actualizó ayer» es charla.
    if todas.iter().any(|p| {
        matches!(
            p.1.as_str(),
            "actualiza" | "actualizame" | "actualizar" | "actualices" | "update"
        )
    }) && tiene(&[
        "sistema",
        "system",
        "pc",
        "ordenador",
        "cachyos",
        "linux",
        "todo",
        "programas",
        "paquetes",
    ]) && !tiene(&["como", "cuando", "how", "when", "no"])
    {
        return Some(Orden::Actualizar);
    }
    if matches!(
        limpio.trim_matches(|c: char| !c.is_alphanumeric()),
        "callate" | "silencio" | "no hables" | "shut up"
    ) {
        return Some(Orden::Voz(None));
    }
    if limpio.contains("habla mas bajo") || limpio.contains("baja la voz") {
        return Some(Orden::Voz(Some(-10)));
    }
    if limpio.contains("habla mas alto") || limpio.contains("sube la voz") {
        return Some(Orden::Voz(Some(10)));
    }
    for (frases, clave, cambio) in [
        (&["habla mas rapido", "mas deprisa"][..], "velocidad", 15),
        (
            &["habla mas lento", "habla mas despacio"][..],
            "velocidad",
            -15,
        ),
        (&["mas agudo", "voz aguda"][..], "tono", 10),
        (&["mas grave", "voz grave"][..], "tono", -10),
        (&["voz de hombre"][..], "hablante", 1),
        (&["voz de mujer"][..], "hablante", 2),
        (
            &["cambia la voz", "cambia de voz", "otra voz"][..],
            "hablante",
            0,
        ),
    ] {
        if frases.iter().any(|f| limpio.contains(f)) {
            return Some(Orden::Estilo(clave, cambio));
        }
    }
    // El verbo manda solo si va al principio, quitando saludos y cortesías: «me gusta cuando
    // abres la ventana» es charla.
    let v = todas
        .iter()
        .position(|p| !es(p, RELLENO) && p.1 != ",")
        .unwrap_or(0);
    let verbo = todas.get(v)?;
    let resto = &todas[v + 1..];

    if let Some(l) = resto
        .iter()
        .position(|p| matches!(p.1.as_str(), "lista" | "list" | "compra"))
    {
        if es(verbo, VACIAR) {
            return Some(Orden::ListaVaciar);
        }
        let antes = articulos(&resto[..l]);
        if es(verbo, ANADIR) || es(verbo, PONER) {
            // «añade pan a la lista» o «añade a la lista de la compra pan».
            let quedan: Vec<Palabra> = resto[l + 1..]
                .iter()
                .skip_while(|p| matches!(p.1.as_str(), "de" | "la" | "compra" | ":" | ","))
                .cloned()
                .collect();
            let v = if antes.is_empty() {
                articulos(&quedan)
            } else {
                antes
            };
            return Some(if v.is_empty() {
                Orden::ListaPreparar(v)
            } else {
                Orden::ListaAnadir(v)
            });
        }
        if es(verbo, QUITAR) {
            return Some(if antes.is_empty() {
                Orden::ListaVaciar
            } else {
                Orden::ListaQuitar(antes)
            });
        }
        if es(verbo, PREPARAR) {
            let fin = resto
                .iter()
                .rposition(|p| p.1 == "compra")
                .unwrap_or(l)
                .max(l);
            return Some(Orden::ListaPreparar(articulos(&resto[fin + 1..])));
        }
        if es(verbo, ABRIR) {
            return Some(Orden::ListaPreparar(Vec::new()));
        }
        if matches!(
            verbo.1.as_str(),
            "lee"
                | "leeme"
                | "dime"
                | "ensena"
                | "enseña"
                | "ensename"
                | "enseñame"
                | "hay"
                | "tengo"
                | "read"
        ) {
            return Some(Orden::ListaLeer);
        }
        return None;
    }
    if es(verbo, PREPARAR) {
        let que = |p: &Palabra| {
            matches!(
                p.1.as_str(),
                "carpeta" | "folder" | "archivo" | "documento" | "fichero" | "file"
            )
        };
        if let Some(i) = resto.iter().position(que) {
            let mut n = &resto[i + 1..];
            while n.first().is_some_and(|p| {
                matches!(
                    p.1.as_str(),
                    "llamada"
                        | "llamado"
                        | "que"
                        | "se"
                        | "llame"
                        | "nueva"
                        | "nuevo"
                        | "con"
                        | "el"
                        | "nombre"
                        | "de"
                        | "texto"
                        | "named"
                        | "called"
                        | ":"
                        | ","
                )
            }) {
                n = &n[1..];
            }
            let fin = n
                .windows(3)
                .position(|w| w[0].1 == "en" && w[1].1 == "el" && w[2].1 == "escritorio")
                .unwrap_or(n.len());
            let nombre = n[..fin]
                .iter()
                .map(|p| p.0.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            return Some(if matches!(resto[i].1.as_str(), "carpeta" | "folder") {
                Orden::CrearCarpeta(nombre)
            } else {
                Orden::CrearDocumento(nombre)
            });
        }
    }
    if tiene(&["youtube"]) && (es(verbo, ABRIR) || es(verbo, PONER) || es(verbo, BUSCAR)) {
        let q: Vec<Palabra> = resto
            .iter()
            .filter(|p| p.1 != "youtube" && p.1 != ",")
            .cloned()
            .collect();
        return Some(Orden::YouTube(recortar(&q)));
    }
    if tiene(&["spotify"]) && (es(verbo, ABRIR) || es(verbo, PONER) || es(verbo, BUSCAR)) {
        let q: Vec<Palabra> = resto
            .iter()
            .filter(|p| p.1 != "spotify" && p.1 != ",")
            .cloned()
            .collect();
        return Some(Orden::Spotify(recortar(&q)));
    }
    let pedido = recortar(resto);
    if es(verbo, PONER) {
        if pedido.is_empty() {
            return tiene(&["musica", "music"]).then(|| Orden::Spotify(String::new()));
        }
        return Some(Orden::YouTube(pedido));
    }
    if pedido.is_empty() {
        return None;
    }
    if es(verbo, ABRIR) {
        return Some(Orden::Abrir(pedido));
    }
    if es(verbo, BUSCAR) {
        return Some(Orden::BuscarEnInternet(pedido));
    }
    if es(verbo, ANADIR) {
        // Una nota se guarda tal cual, sin recortar.
        let t: Vec<&str> = resto.iter().map(|p| p.0.as_str()).collect();
        let t = t.join(" ").replace(" ,", ",").replace(" :", ":");
        return Some(Orden::Nota(
            t.trim_start_matches([':', ',', ' ']).to_string(),
        ));
    }
    None
}

// ---------- hacerlas ----------

fn lanzar(programa: &str, args: &[&str]) -> Result<(), String> {
    Command::new("setsid")
        .arg("-f")
        .arg(programa)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())
        .map(|_| ())
}

fn url(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// Dirección del primer vídeo, si está `yt-dlp`; si no, la búsqueda.
fn video(q: &str) -> String {
    let id = Command::new("timeout")
        .args([
            "15",
            "yt-dlp",
            "--ignore-config",
            "--flat-playlist",
            "--print",
            "id",
        ])
        .arg(format!("ytsearch1:{q}"))
        .stdin(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|i| {
            i.len() == 11
                && i.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    match id {
        Some(i) => format!("https://www.youtube.com/watch?v={i}"),
        None => format!("https://www.youtube.com/results?search_query={}", url(q)),
    }
}

const PAGINAS: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com"),
    ("google", "https://www.google.com"),
    ("gmail", "https://mail.google.com"),
    ("netflix", "https://www.netflix.com"),
    ("twitch", "https://www.twitch.tv"),
    ("whatsapp", "https://web.whatsapp.com"),
    ("github", "https://github.com"),
    ("spotify", "https://open.spotify.com"),
];

/// Ficha `.desktop` que mejor encaja con un nombre.
fn aplicacion(pedido: &str) -> Option<(String, PathBuf)> {
    let casa = PathBuf::from(std::env::var_os("HOME")?);
    let datos = crate::complementos::datos_usuario().ok()?;
    let dirs = [
        escritorio::carpeta(),
        datos.join("applications"),
        "/usr/local/share/applications".into(),
        "/usr/share/applications".into(),
        casa.join(".local/share/flatpak/exports/share/applications"),
        "/var/lib/flatpak/exports/share/applications".into(),
    ];
    let p = llano(pedido);
    dirs.iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|f| f.extension().is_some_and(|e| e == "desktop"))
        .filter_map(|f| {
            let t = fs::read_to_string(&f).ok()?;
            let oculta = ["NoDisplay", "Hidden"]
                .iter()
                .any(|k| escritorio::campo(&t, k).is_some_and(|v| v == "true"));
            if oculta {
                return None;
            }
            let puntos = ["Name[es]", "Name"]
                .iter()
                .filter_map(|k| escritorio::campo(&t, k))
                .filter_map(|n| parecido(&llano(&n), &p))
                .min()?;
            let nombre =
                escritorio::campo(&t, "Name[es]").or_else(|| escritorio::campo(&t, "Name"))?;
            Some((puntos, nombre, f))
        })
        .min_by_key(|(puntos, nombre, _)| (*puntos, nombre.len()))
        .map(|(_, n, f)| (n, f))
}

/// Cuanto menor, mejor; `None` si no tienen que ver.
fn parecido(nombre: &str, pedido: &str) -> Option<u8> {
    let junto = |s: &str| s.replace([' ', '-'], "");
    if nombre == pedido || junto(nombre) == junto(pedido) {
        Some(0)
    } else if nombre.split_whitespace().next() == Some(pedido) {
        Some(1)
    } else if nombre.starts_with(pedido) && pedido.len() > 2 {
        Some(2)
    } else if nombre.split_whitespace().any(|n| n == pedido) {
        Some(3)
    } else {
        None
    }
}

fn abrir(pedido: &str) -> Result<String, String> {
    if let Some((nombre, f)) = aplicacion(pedido) {
        lanzar("gio", &["launch", &f.to_string_lossy()])?;
        return Ok(format!("{} {nombre}.", dos("Abriendo", "Opening")));
    }
    if let Some((_, u)) = PAGINAS.iter().find(|(n, _)| *n == llano(pedido)) {
        lanzar("xdg-open", &[u])?;
        return Ok(format!("{} {pedido}.", dos("Abriendo", "Opening")));
    }
    Err(format!(
        "{} «{pedido}».",
        dos("No encuentro", "I can't find")
    ))
}

fn ruta_lista() -> PathBuf {
    escritorio::carpeta().join(dos("Lista de la compra.txt", "Shopping list.txt"))
}

fn leer_lista(ruta: &Path) -> Vec<String> {
    fs::read_to_string(ruta)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().trim_start_matches("- ").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn guardar_lista(ruta: &Path, v: &[String]) -> Result<(), String> {
    let t: String = v.iter().map(|a| format!("- {a}\n")).collect();
    fs::write(ruta, t).map_err(|e| e.to_string())
}

fn anadir(ruta: &Path, nuevos: &[String]) -> Result<Vec<String>, String> {
    let mut v = leer_lista(ruta);
    for n in nuevos {
        if !v.iter().any(|x| llano(x) == llano(n)) {
            v.push(n.clone());
        }
    }
    guardar_lista(ruta, &v)?;
    Ok(v)
}

/// Cumple la orden y devuelve lo que dice el robot.
pub fn hacer(o: &Orden) -> Result<String, String> {
    let lista = ruta_lista();
    Ok(match o {
        Orden::YouTube(q) if q.is_empty() => {
            lanzar("xdg-open", &["https://www.youtube.com"])?;
            dos("Abriendo YouTube.", "Opening YouTube.").into()
        }
        Orden::YouTube(q) => {
            lanzar("xdg-open", &[&video(q)])?;
            format!("{} «{q}».", dos("Te pongo en YouTube", "On YouTube:"))
        }
        Orden::Spotify(q) if q.is_empty() => abrir("spotify")?,
        Orden::Spotify(q) => {
            lanzar("xdg-open", &[&format!("spotify:search:{}", url(q))])?;
            format!(
                "{} «{q}».",
                dos("Busco en Spotify", "Searching Spotify for")
            )
        }
        Orden::BuscarEnInternet(q) => {
            lanzar(
                "xdg-open",
                &[&format!("https://www.google.com/search?q={}", url(q))],
            )?;
            format!("{} «{q}».", dos("Busco", "Searching for"))
        }
        Orden::Abrir(p) => abrir(p)?,
        Orden::ListaPreparar(n) => {
            let v = anadir(&lista, n)?;
            lanzar("xdg-open", &[&lista.to_string_lossy()])?;
            if v.is_empty() {
                dos(
                    "Lista preparada en tu escritorio. Dime qué apunto.",
                    "List ready on your desktop. Tell me what to add.",
                )
                .into()
            } else {
                format!("{} {}.", dos("Tu lista:", "Your list:"), v.join(", "))
            }
        }
        Orden::ListaAnadir(n) => {
            let v = anadir(&lista, n)?;
            format!(
                "{} {}. {} {}.",
                dos("Apuntado:", "Added:"),
                n.join(", "),
                dos("En la lista hay", "Items on the list:"),
                v.len()
            )
        }
        Orden::ListaQuitar(n) => {
            let antes = leer_lista(&lista);
            let v: Vec<String> = antes
                .iter()
                .filter(|a| !n.iter().any(|x| llano(x) == llano(a)))
                .cloned()
                .collect();
            if v.len() == antes.len() {
                return Err(dos("Eso no está en la lista.", "That is not on the list.").into());
            }
            guardar_lista(&lista, &v)?;
            format!("{} {}.", dos("Quitado:", "Removed:"), n.join(", "))
        }
        Orden::ListaVaciar => {
            // A la papelera: se puede recuperar.
            if lista.exists() {
                lanzar("gio", &["trash", &lista.to_string_lossy()])?;
            }
            dos(
                "Lista vacía. La anterior está en la papelera.",
                "List cleared. The old one is in the trash.",
            )
            .into()
        }
        Orden::ListaLeer => match leer_lista(&lista) {
            v if v.is_empty() => dos("La lista está vacía.", "The list is empty.").into(),
            v => format!(
                "{} {}.",
                dos("En la lista hay:", "On the list:"),
                v.join(", ")
            ),
        },
        Orden::Nota(t) => {
            let r = escritorio::carpeta().join(dos("Notas.txt", "Notes.txt"));
            let mut antes = fs::read_to_string(&r).unwrap_or_default();
            if !antes.is_empty() && !antes.ends_with('\n') {
                antes.push('\n');
            }
            fs::write(&r, format!("{antes}- {t}\n")).map_err(|e| e.to_string())?;
            format!("{} {t}", dos("Apuntado en Notas:", "Noted:"))
        }
        Orden::Equipo(t) => crate::robot_equipo::responder(*t)?,
        Orden::Vigilia(v) => crate::robot_vigilia::hacer(*v)?,
        Orden::Nombre(n) => {
            crate::robot::cambiar_nombre(n)?;
            format!("{} «{n}».", dos("A partir de ahora me llamo", "My name is now"))
        }
        Orden::NombreActual => format!("{} {}.", dos("Me llamo", "My name is"), crate::robot::nombre()),
        Orden::PerfilVoz(p) => crate::robot::perfil_voz(*p)?,
        Orden::Voces => crate::robot::listar_voces(),
        Orden::SeleccionarVoz(n) => crate::robot::seleccionar_voz(n)?,
        Orden::ModeloVoz(n) => crate::robot::seleccionar_modelo_voz(n)?,
        Orden::Recordatorio(r) => crate::robot_recordatorios::hacer(r)?,
        Orden::Fecha => {
            let o = Command::new("date").arg("+%A %d/%m/%Y").output().map_err(|e|e.to_string())?;
            if !o.status.success() { return Err(dos("No pude leer la fecha.", "Cannot read date.").into()); }
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        },
        Orden::Encendido => {
            let u = fs::read_to_string("/proc/uptime").map_err(|e|e.to_string())?;
            let s = u.split_whitespace().next().and_then(|x|x.split('.').next()).and_then(|x|x.parse::<u64>().ok()).ok_or("uptime")?;
            format!("{} {} h {} min.", dos("El PC lleva encendido", "The PC has been on for"), s/3600, s/60%60)
        },
        Orden::Ayuda => dos(
            "Puedo abrir apps, buscar música, leer datos de hardware, tomar notas, programar recordatorios, temporizadores y pomodoros, evitar temporalmente la suspensión, cambiar mi nombre y ajustar mi voz. Prueba «estado de vigilia», «llámate Gea» o «pon voz dulce».",
            "I can open apps, find music, read hardware data, take notes, schedule reminders, timers and pomodoros, temporarily inhibit sleep, change my name and adjust my voice."
        ).into(),
        Orden::Estilo(clave, cambio) => {
            let v = crate::robot::variar(clave, *cambio)?;
            let que = match *clave {
                "velocidad" => dos("Velocidad:", "Speed:"),
                "tono" => dos("Tono:", "Pitch:"),
                _ => dos("Voz:", "Voice:"),
            };
            format!("{que} {v}. {}", dos("¿Así mejor?", "Better?"))
        }
        Orden::Voz(cambio) => {
            let ahora = i16::from(crate::robot::volumen(None)?);
            // Bajar nunca lo deja mudo: para eso está «cállate».
            let v = cambio.map_or(0, |c| (ahora + c).clamp(5, 100));
            let v = crate::robot::volumen(Some(v as u8))?;
            if v == 0 {
                dos("Vale, me callo.", "OK, I'll be quiet.").into()
            } else {
                format!("{} {v} %.", dos("Ahora hablo al", "Now speaking at"))
            }
        }
        Orden::Tiempo(dia) => crate::robot_extras::tiempo(*dia)?,
        Orden::Ciudad(c) => crate::robot_extras::poner_ciudad(c)?,
        Orden::Recordar(t) => crate::robot_extras::recordar(t)?,
        Orden::QueRecuerdas => crate::robot_extras::que_recuerdas(),
        Orden::Olvidar(t) => crate::robot_extras::olvidar(t)?,
        Orden::Aprender(f, o) => crate::robot_extras::aprender(f, o)?,
        Orden::Actualizar => {
            crate::actualizaciones::sistema()?;
            dos(
                "Te abro la actualización. Revisa la lista, acepta y escribe tu contraseña allí.",
                "Opening the update. Check the list, accept it and type your password there.",
            )
            .into()
        }
        Orden::CrearCarpeta(n) => {
            let n = if n.is_empty() {
                dos("Carpeta nueva", "New folder")
            } else {
                n
            };
            escritorio::crear_carpeta(&escritorio::carpeta(), n)?;
            format!(
                "{} «{n}».",
                dos("He creado la carpeta", "Created the folder")
            )
        }
        Orden::CrearDocumento(n) => {
            let n = if n.is_empty() {
                dos("Documento nuevo", "New document")
            } else {
                n
            };
            let n = escritorio::crear_documento(&escritorio::carpeta(), n)?;
            format!("{} «{n}».", dos("He creado", "Created"))
        }
        Orden::Hora => {
            let o = Command::new("date")
                .arg("+%-I:%M")
                .output()
                .map_err(|e| e.to_string())?;
            format!(
                "{} {}.",
                dos("Son las", "It's"),
                String::from_utf8_lossy(&o.stdout).trim()
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn entiende_las_ordenes_habladas_de_cada_dia() {
        use Orden::*;
        for (t, o) in [
            ("Ábreme YouTube", YouTube("".into())),
            (
                "abreme youtube un video de gatos graciosos",
                YouTube("gatos graciosos".into()),
            ),
            (
                "Pon en YouTube el tráiler de Zelda.",
                YouTube("tráiler de Zelda".into()),
            ),
            ("ponme una canción de Rosalía", YouTube("Rosalía".into())),
            ("Abre Spotify", Spotify("".into())),
            ("pon Estopa en Spotify", Spotify("Estopa".into())),
            ("pon música", Spotify("".into())),
            (
                "oye robot, abre la calculadora por favor",
                Abrir("calculadora".into()),
            ),
            (
                "busca recetas de tortilla",
                BuscarEnInternet("recetas de tortilla".into()),
            ),
            (
                "Prepárame un bloc de notas con mi lista de la compra: leche, pan y huevos",
                ListaPreparar(v(&["leche", "pan", "huevos"])),
            ),
            ("prepárame la lista de la compra", ListaPreparar(vec![])),
            (
                "prepara mi lista de compra con arroz y dos botellas de aceite",
                ListaPreparar(v(&["arroz", "dos botellas de aceite"])),
            ),
            (
                "añade tomates y queso a la lista de la compra",
                ListaAnadir(v(&["tomates", "queso"])),
            ),
            ("apunta a la lista café", ListaAnadir(v(&["café"]))),
            ("quita el pan de la lista", ListaQuitar(v(&["pan"]))),
            ("borra la lista", ListaVaciar),
            ("¿Qué hay en la lista de la compra?", ListaLeer),
            (
                "apunta: llamar a mamá, mañana",
                Nota("llamar a mamá, mañana".into()),
            ),
            ("¿Qué hora es?", Hora),
            ("¡Cállate!", Voz(None)),
            ("pon voz de mujer", Estilo("hablante", 2)),
            ("habla más despacio", Estilo("velocidad", -15)),
            (
                "¿cuánta RAM tengo?",
                Equipo(crate::robot_equipo::Tema::Memoria),
            ),
            ("habla más bajo", Voz(Some(-10))),
            ("puede actualizar el sistema operativo?", Actualizar),
            ("actualiza el PC", Actualizar),
            ("tiempo de hoy", Tiempo(0)),
            ("¿Qué tiempo hace?", Tiempo(0)),
            ("¿va a llover mañana?", Tiempo(1)),
            (
                "Mi ciudad es Alcalá de Henares.",
                Ciudad("Alcalá de Henares".into()),
            ),
            (
                "Recuerda que mi gata se llama Luna",
                Recordar("mi gata se llama Luna".into()),
            ),
            ("¿qué recuerdas de mí?", QueRecuerdas),
            (
                "cuando te diga modo juego, abre Fortnite",
                Aprender("modo juego".into(), "abre Fortnite".into()),
            ),
            (
                "crea una carpeta llamada Fotos de verano en el escritorio",
                CrearCarpeta("Fotos de verano".into()),
            ),
            (
                "créame un documento de texto: ideas",
                CrearDocumento("ideas".into()),
            ),
            ("crea una carpeta", CrearCarpeta("".into())),
        ] {
            assert_eq!(entender(t), Some(o), "{t}");
        }
    }

    #[test]
    fn agenda_no_interpreta_el_texto_del_aviso_como_orden() {
        use crate::robot_recordatorios::Recordatorio as R;
        assert_eq!(
            entender("Recuérdame en 10 minutos apagar el PC"),
            Some(Orden::Recordatorio(R::Crear {
                segundos: 600,
                texto: "apagar el PC".into()
            }))
        );
        assert_eq!(
            entender("avísame en  2   horas llamar a mamá"),
            Some(Orden::Recordatorio(R::Crear {
                segundos: 7200,
                texto: "llamar a mamá".into()
            }))
        );
        assert!(matches!(
            entender("temporizador de 5 minutos"),
            Some(Orden::Recordatorio(R::Crear { segundos: 300, .. }))
        ));
        assert!(matches!(
            entender("pomodoro"),
            Some(Orden::Recordatorio(R::Crear { segundos: 1500, .. }))
        ));
        assert!(matches!(
            entender("descanso de pomodoro"),
            Some(Orden::Recordatorio(R::Crear { segundos: 300, .. }))
        ));
        assert_eq!(
            entender("mis recordatorios"),
            Some(Orden::Recordatorio(R::Listar))
        );
        assert_eq!(
            entender("cancela el recordatorio 123456"),
            Some(Orden::Recordatorio(R::Cancelar("123456".into())))
        );
        for mal in [
            "recuérdame en 10 minutos",
            "temporizador 0 segundos",
            "temporizador 999999999 horas",
            "cancela recordatorio ../../x",
        ] {
            assert_eq!(entender(mal), Some(Orden::Recordatorio(R::Uso)), "{mal}");
        }
        for charla in [
            "no me recuerdes en 10 minutos",
            "ayer dije temporizador de 5 minutos",
            "¿es útil un pomodoro?",
        ] {
            assert!(
                !matches!(entender(charla), Some(Orden::Recordatorio(R::Crear { .. }))),
                "{charla}"
            );
        }
        assert_eq!(entender("qué fecha es"), Some(Orden::Fecha));
        assert_eq!(entender("tiempo encendido del PC"), Some(Orden::Encendido));
    }

    #[test]
    fn entiende_vigilia_nombre_y_voces() {
        use crate::robot::PerfilVoz::*;
        use crate::robot_vigilia::Vigilia::*;
        for (t, o) in [
            (
                "desactiva modo ahorro o suspensión",
                Orden::Vigilia(Activar),
            ),
            (
                "Oye robot, mantén el PC despierto por favor",
                Orden::Vigilia(Activar),
            ),
            ("vuelve a activar la suspensión", Orden::Vigilia(Desactivar)),
            ("estado de vigilia", Orden::Vigilia(Estado)),
            ("Llámate Canela", Orden::Nombre("Canela".into())),
            ("¿Cómo te llamas?", Orden::NombreActual),
            ("Pon una voz más mona", Orden::PerfilVoz(Dulce)),
            ("Pon voz tranquila", Orden::PerfilVoz(Serena)),
            ("Pon voz animada", Orden::PerfilVoz(Animada)),
            ("Pon voz natural", Orden::PerfilVoz(Natural)),
            ("¿Qué voces tienes?", Orden::Voces),
            ("Elige la voz Luna", Orden::SeleccionarVoz("Luna".into())),
            (
                "Usa el modelo de voz Canela",
                Orden::ModeloVoz("Canela".into()),
            ),
            ("¿Qué puedes hacer?", Orden::Ayuda),
        ] {
            assert_eq!(entender(t), Some(o), "{t}");
        }
        for t in [
            "no desactives la suspensión",
            "¿cómo desactivo la suspensión?",
            "dijo desactiva la suspensión",
            "desactiva la suspensión y apaga el PC",
            "ayer dije llámate Canela",
            "no cambies tu nombre a Canela",
        ] {
            assert!(
                !matches!(
                    entender(t),
                    Some(Orden::Vigilia(_) | Orden::Nombre(_) | Orden::PerfilVoz(_))
                ),
                "{t}"
            );
        }
    }

    #[test]
    fn la_charla_no_ejecuta_nada() {
        for t in [
            "hola",
            "¿Qué tal estás?",
            "me gusta cuando abres la ventana",
            "ayer fui a la compra",
            "no quiero actualizar el sistema",
            "hace tiempo que no hablamos",
            "cuánto tiempo sin verte",
            "¿recuerdas aquel día?",
            "abre",
            "¿Te gusta YouTube?",
            "",
        ] {
            assert_eq!(entender(t), None, "{t}");
        }
    }

    #[test]
    fn las_frases_ensenadas_solo_llevan_a_ordenes_conocidas() {
        let a = std::collections::BTreeMap::from([
            ("modo juego".to_string(), "abre Fortnite".to_string()),
            ("hola".to_string(), "rm -rf /".to_string()),
        ]);
        assert_eq!(
            entender_con("¡Modo juego!", &a),
            Some(Orden::Abrir("Fortnite".into()))
        );
        assert_eq!(entender_con("hola", &a), None);
    }

    #[test]
    fn preguntar_por_las_actualizaciones_no_las_lanza() {
        for t in [
            "¿cómo se actualiza el sistema?",
            "¿cuándo actualizar el PC?",
        ] {
            assert_ne!(entender(t), Some(Orden::Actualizar), "{t}");
        }
    }

    #[test]
    fn reconoce_programas_por_su_nombre() {
        assert_eq!(parecido("spotify (launcher)", "spotify"), Some(1));
        assert_eq!(parecido("rocket league", "rocketleague"), Some(0));
        assert_eq!(parecido("calculadora", "ca"), None);
        assert_eq!(url("a b&ñ"), "a%20b%26%C3%B1");
    }
}
