//! Enrutador de subcomandos CLI unificado bajo el único binario `gea`.
//!
//! Todos los subcomandos se interceptan **antes** de inicializar GTK4 para funcionar
//! en TTY y entornos headless. Sin crates externos (`std::env::args`).

use crate::{
    biblioteca, captura, catalogo,
    color::{de_imagen, Color},
    componentes, cursores, decoracion, escritorio, explorador, hardware,
    idioma::{self, Idioma},
    importar, instalar, juego, paquetes,
    plataforma::{detectar_plataformas, sesion_instalada},
    proveedores::FUENTES,
    robot, rollback,
    rotar::{decidir, Decision},
    traductor, ventanas,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccionCli {
    Gui {
        smoke: bool,
        preview: bool,
    },
    Ayuda,
    Version,
    Panic,
    Watchdog {
        copia_id: String,
        segundos: u64,
    },
    Install(Vec<String>),
    Import(Vec<String>),
    Rotate(Vec<String>),
    Pause,
    /// Guarda el escritorio actual como perfil, con el fondo de cada monitor.
    Save(String),
    /// Abre un proyecto en una ventana aislada.
    Demo(Vec<String>),
    /// Iconos de la carpeta Escritorio: `on`, `off` o `list`.
    Desktop(Vec<String>),
    /// Cursor del ratón: `list`, `use <nombre>`, `get <proyecto> <paquete>` o `undo`.
    Cursor(Vec<String>),
    /// Charla con la mascota: mensajes en JSON, o `setup <motor> <modelo>`.
    Robot(Vec<String>),
    /// Captura de pantalla: `area` o `screen`.
    Shot(Vec<String>),
    Style(Vec<String>),
    Apps(Vec<String>),
    Pet(Vec<String>),
    Updates(Vec<String>),
    Update(Vec<String>),
    Colors(Vec<String>),
    Shells(Vec<String>),
    Window(Vec<String>),
    Components(Vec<String>),
    Scan(Vec<String>),
    Flatpak(Vec<String>),
    Translate(Vec<String>),
}

/// Parsea `args` (sin `argv[0]`) en una acción CLI o devuelve un error legible.
pub fn parsear_args(args: &[String]) -> Result<AccionCli, String> {
    let es = idioma::es_espanol();
    let Some(primero) = args.first() else {
        return Ok(AccionCli::Gui {
            smoke: false,
            preview: false,
        });
    };

    let resto: Vec<String> = args[1..].to_vec();
    match primero.as_str() {
        "-h" | "--help" | "help" => Ok(AccionCli::Ayuda),
        "-V" | "--version" | "version" => Ok(AccionCli::Version),
        "--smoke" => Ok(AccionCli::Gui {
            smoke: true,
            preview: false,
        }),
        "--preview" => Ok(AccionCli::Gui {
            smoke: false,
            preview: true,
        }),
        "--explorar" | "--apariencia" | "--componentes" => Ok(AccionCli::Gui {
            smoke: false,
            preview: false,
        }),
        "panic" => {
            if resto.iter().any(|a| a == "-h" || a == "--help") {
                Ok(AccionCli::Ayuda)
            } else {
                Ok(AccionCli::Panic)
            }
        }
        "--watchdog" => {
            let Some(copia_id) = args.get(1) else {
                return Err(if es {
                    "Falta <copia_id> tras --watchdog".into()
                } else {
                    "Missing <backup_id> after --watchdog".into()
                });
            };
            if !rollback::copia_id_seguro(copia_id) {
                return Err(if es {
                    format!("Identificador de copia no seguro: {copia_id}")
                } else {
                    format!("Unsafe backup identifier: {copia_id}")
                });
            }
            let segundos = match args
                .iter()
                .position(|a| a == "--segundos" || a == "--seconds")
            {
                Some(i) => args
                    .get(i + 1)
                    .ok_or_else(|| {
                        if es {
                            "Falta el valor tras --segundos".to_string()
                        } else {
                            "Missing value after --seconds".to_string()
                        }
                    })?
                    .parse::<u64>()
                    .map_err(|_| {
                        if es {
                            "Valor inválido para --segundos".to_string()
                        } else {
                            "Invalid value for --seconds".to_string()
                        }
                    })?,
                None => rollback::SEGUNDOS_POR_DEFECTO,
            };
            Ok(AccionCli::Watchdog {
                copia_id: copia_id.clone(),
                segundos,
            })
        }
        "install" | "instalar" => Ok(AccionCli::Install(resto)),
        "import" | "importar" => Ok(AccionCli::Import(resto)),
        "rotate" | "rotar" => Ok(AccionCli::Rotate(resto)),
        "pause" | "pausa" => Ok(AccionCli::Pause),
        "demo" => Ok(AccionCli::Demo(resto)),
        "save" | "guardar" => {
            let nombre = args[1..].join(" ").trim().to_string();
            if nombre.is_empty() || nombre.starts_with('-') {
                Err("uso: gea save <nombre>".into())
            } else {
                Ok(AccionCli::Save(nombre))
            }
        }
        "update" | "actualizar" => Ok(AccionCli::Update(resto)),
        "updates" | "actualizaciones" => Ok(AccionCli::Updates(resto)),
        "pet" | "mascota" => Ok(AccionCli::Pet(resto)),
        "apps" | "aplicaciones" => Ok(AccionCli::Apps(resto)),
        "style" | "estilo" => Ok(AccionCli::Style(resto)),
        "shot" | "captura" => Ok(AccionCli::Shot(resto)),
        "robot" => Ok(AccionCli::Robot(resto)),
        "cursor" => Ok(AccionCli::Cursor(resto)),
        "desktop" | "escritorio" => Ok(AccionCli::Desktop(resto)),
        "colors" | "colores" => Ok(AccionCli::Colors(resto)),
        "shells" => Ok(AccionCli::Shells(resto)),
        "window" | "mover" => Ok(AccionCli::Window(resto)),
        "components" | "componentes" => Ok(AccionCli::Components(resto)),
        "scan" | "barrer" => Ok(AccionCli::Scan(resto)),
        "flatpak" | "revisar-flatpak" => Ok(AccionCli::Flatpak(resto)),
        "translate" | "traducir" => Ok(AccionCli::Translate(resto)),
        otro => Err(if es {
            format!("Subcomando desconocido: '{otro}'. Usa `gea --help`.")
        } else {
            format!("Unknown subcommand: '{otro}'. Run `gea --help`.")
        }),
    }
}

pub fn texto_ayuda(es: bool) -> &'static str {
    if es {
        "Gea — Gestor visual y reversible de escritorios Linux\n\n\
USO:\n\
  gea [OPCIONES]\n\
  gea <SUBCOMANDO> [ARGUMENTOS]\n\n\
OPCIONES:\n\
  --smoke                         Construye la ventana GTK4 sin mostrarla\n\
  --preview                       Abre la vista previa\n\
  -V, --version                   Muestra la versión\n\
  -h, --help                      Muestra esta ayuda\n\
  --watchdog <id> [--segundos N]  Guardián interno de auto-rollback\n\n\
SUBCOMANDOS:\n\
  panic                           Restaura la copia pendiente o la más reciente (TTY)\n\
  install <id> [opciones]         Simula/instala un repo (alias: instalar)\n\
  import <url>                    Añade y descarga un repo público (alias: importar)\n\
  rotate [--aplicar]              Simula o rota escritorio (alias: rotar)\n\
  demo <id|carpeta> [--monitor M] Prueba un proyecto en una ventana aislada\n\
  save <nombre>                   Guarda el escritorio actual y sus fondos (alias: guardar)\n\
  cursor <list|use|get|undo>      Cursores del ratón\n\
  shot <area|screen>              Captura de pantalla (alias: captura)\n\
  robot <json>                    Charla con la mascota (IA local)\n\
  desktop <on|off|list>           Iconos de la carpeta Escritorio (alias: escritorio)\n\
  update [install|back]           Pone la última Gea publicada, o vuelve a la anterior (alias: actualizar)\n\
  updates [repair|system]         Repara tras actualizar Hyprland o actualiza el sistema (alias: actualizaciones)\n\
  apps                            Menú de aplicaciones (alias: aplicaciones)\n\
  style [panel]                   Fondos, colores y estilo sobre cualquier tema (alias: estilo)\n\
  pet <on|add|monitor>            Mascotas de escritorio como Bongo Cat (alias: mascota)\n\
  pause                           Comprueba si hay un juego abierto (alias: pausa)\n\
  colors <dir> [color]            Analiza colores dominantes de fondos (alias: colores)\n\
  shells [--todos | <id>]         Lista e inspecciona shells completos\n\
  window <0xDIR> <lado>           Mueve una ventana a otro monitor (alias: mover)\n\
  components <dir|--session>      Diagnostica componentes sin IA (alias: componentes)\n\
  scan [cat] [--buscar txt]       Actualiza o busca en el catálogo (alias: barrer)\n\
  flatpak <url>                   Revisa permisos de una app Flathub (alias: revisar-flatpak)\n\
  translate <dir> [--aplicar]     Detecta/traduce textos de UI (--ia usa modelo local) (alias: traducir)"
    } else {
        "Gea — Visual and reversible Linux desktop manager\n\n\
USAGE:\n\
  gea [OPTIONS]\n\
  gea <SUBCOMMAND> [ARGS]\n\n\
OPTIONS:\n\
  --smoke                         Build the GTK4 window without showing it\n\
  --preview                       Open preview mode\n\
  -V, --version                   Print version\n\
  -h, --help                      Show this help message\n\
  --watchdog <id> [--seconds N]   Internal auto-rollback watchdog\n\n\
SUBCOMMANDS:\n\
  panic                           Restore pending or latest valid backup (TTY)\n\
  install <id> [options]          Simulate/install a repo (--apply, --hardware, --auto-rollback)\n\
  import <url>                    Add and clone a public repository\n\
  rotate [--apply]                Simulate or rotate desktop profile\n\
  demo <id|folder> [--monitor M]  Try a project in an isolated window\n\
  save <name>                     Save the current desktop and its wallpapers\n\
  cursor <list|use|get|undo>      Mouse cursors\n\
  shot <area|screen>              Take a screenshot\n\
  robot <json>                    Chat with the desktop pet (local AI)\n\
  desktop <on|off|list>           Desktop folder icons (alias: escritorio)\n\
  update [install|back]           Install the latest Gea release, or go back\n\
  updates [repair|system]         Repair after a Hyprland update, or update the system\n\
  apps                            Application menu\n\
  style [panel]                   Wallpapers, colors and style over any theme\n\
  pet <on|add|monitor>            Desktop pets such as Bongo Cat\n\
  pause                           Check whether a game is currently running\n\
  colors <dir> [color]            Analyze dominant colors in wallpapers\n\
  shells [--all | <id>]           List and inspect full shells\n\
  window <0xADDR> <side>          Move a window to an adjacent monitor\n\
  components <dir|--session>      Analyze components offline (no AI)\n\
  scan [cat] [--search txt]       Refresh or search the public catalog\n\
  flatpak <url>                   Inspect a Flathub app without installing\n\
  translate <dir> [--apply]       Scan/translate UI strings in dotfiles/QML/PLM"
    }
}

pub fn ejecutar(accion: AccionCli) -> Result<(), String> {
    let es = idioma::es_espanol();
    match accion {
        AccionCli::Gui { .. } => Ok(()),
        AccionCli::Ayuda => {
            println!("{}", texto_ayuda(es));
            Ok(())
        }
        AccionCli::Version => {
            println!("gea {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        AccionCli::Panic => cmd_panic(es),
        AccionCli::Watchdog { copia_id, segundos } => cmd_watchdog(&copia_id, segundos, es),
        AccionCli::Install(a) => cmd_install(&a, es),
        AccionCli::Import(a) => cmd_import(&a, es),
        AccionCli::Rotate(a) => cmd_rotate(&a, es),
        AccionCli::Demo(a) => ejecutar_demo(&a),
        AccionCli::Save(nombre) => ejecutar_guardar(&nombre),
        AccionCli::Pause => {
            let activo = juego::hay_juego();
            println!(
                "{}",
                if es {
                    if activo {
                        "PAUSAR fondo animado"
                    } else {
                        "fondo animado activo"
                    }
                } else if activo {
                    "PAUSE animated wallpaper"
                } else {
                    "animated wallpaper active"
                }
            );
            Ok(())
        }
        AccionCli::Colors(a) => cmd_colors(&a, es),
        AccionCli::Shells(a) => cmd_shells(&a, es),
        AccionCli::Window(a) => cmd_window(&a, es),
        AccionCli::Components(a) => cmd_components(&a, es),
        AccionCli::Scan(a) => cmd_scan(&a, es),
        AccionCli::Flatpak(a) => cmd_flatpak(&a, es),
        AccionCli::Translate(a) => cmd_translate(&a, es),
        AccionCli::Desktop(a) => cmd_desktop(&a),
        AccionCli::Cursor(a) => cmd_cursor(&a),
        AccionCli::Update(a) => crate::actualizar::orden(&a),
        AccionCli::Updates(a) => crate::actualizaciones::orden(&a),
        AccionCli::Pet(a) => crate::mascotas::orden(&a),
        AccionCli::Apps(a) => crate::aplicaciones::orden(&a),
        AccionCli::Style(a) => crate::estilo::orden(&a),
        AccionCli::Shot(a) => {
            let modo = match a.first().map(String::as_str) {
                None | Some("area" | "zona") => captura::Modo::Zona,
                Some("screen" | "pantalla") => captura::Modo::Todo,
                _ => return Err("gea shot <area|screen>".into()),
            };
            if let Some(f) = captura::hacer(modo)? {
                println!("{}", f.display());
            }
            Ok(())
        }
        AccionCli::Robot(a) => match a.as_slice() {
            [s, programa, modelo] if s == "setup" => {
                robot::configurar(programa, modelo, robot::Parte::Cabeza)
            }
            [s, programa, modelo] if s == "setup-hearing" => {
                robot::configurar(programa, modelo, robot::Parte::Oido)
            }
            [s, programa, modelo] if s == "setup-voice" => {
                robot::configurar(programa, modelo, robot::Parte::Voz)
            }
            [s, modelo] if s == "setup-big" => robot::elegir_grande(modelo),
            [s, id] if s == "reminder-fire" => crate::robot_recordatorios::disparar(id),
            [s, texto] if s == "speak" => robot::decir(texto),
            [s, nombre] if s == "name" => robot::cambiar_nombre(nombre),
            [s] if s == "name" => {
                println!("{}", robot::nombre());
                Ok(())
            }
            [s, nombre] if s == "voice" => robot::seleccionar_voz(nombre).map(|t| println!("{t}")),
            [s, nombre] if s == "voice-model" => {
                robot::seleccionar_modelo_voz(nombre).map(|t| println!("{t}"))
            }
            [s] if s == "voices" => {
                println!("{}", robot::listar_voces());
                Ok(())
            }
            [s, perfil] if s == "voice-style" => {
                let p = match perfil.as_str() {
                    "natural" => robot::PerfilVoz::Natural,
                    "dulce" => robot::PerfilVoz::Dulce,
                    "serena" => robot::PerfilVoz::Serena,
                    "animada" => robot::PerfilVoz::Animada,
                    _ => return Err("natural | dulce | serena | animada".into()),
                };
                robot::perfil_voz(p).map(|t| println!("{t}"))
            }
            [s] if s == "settings" => {
                println!("{}", robot::ajustes_json());
                Ok(())
            }
            [s, clave, v] if s == "set" => {
                let v = v.parse().map_err(|_| "gea robot set <ajuste> <0-255>")?;
                robot::ajustar(clave, v)
            }
            [s] if s == "volume" => robot::volumen(None).map(|v| println!("{v}")),
            [s, v] if s == "volume" => {
                let v = v.parse().map_err(|_| "gea robot volume <0-100>")?;
                robot::volumen(Some(v)).map(|v| println!("{v}"))
            }
            [s, wav] if s == "hear" => robot::escuchar(wav).map(|t| println!("{t}")),
            [json] => robot::hablar(json).map(|t| println!("{t}")),
            _ => Err("gea robot '<JSON>' | gea robot setup <llama-server> <modelo.gguf>".into()),
        },
    }
}

fn cmd_cursor(a: &[String]) -> Result<(), String> {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["list"] => {
            let en_uso = cursores::actual().0;
            for c in cursores::disponibles() {
                println!(
                    "{} {}",
                    if c.nombre == en_uso { "*" } else { " " },
                    c.nombre
                );
            }
            Ok(())
        }
        ["use", nombre] => {
            let c = cursores::disponibles()
                .into_iter()
                .find(|c| c.nombre == *nombre)
                .ok_or_else(|| format!("gea cursor list: {nombre}?"))?;
            cursores::usar(&c)
        }
        ["get", proyecto] => {
            for p in cursores::paquetes(proyecto)? {
                println!("{}", p.nombre);
            }
            Ok(())
        }
        ["get", proyecto, paquete] => {
            let p = cursores::paquetes(proyecto)?
                .into_iter()
                .find(|p| p.nombre == *paquete)
                .ok_or_else(|| format!("gea cursor get {proyecto}: {paquete}?"))?;
            println!("{}", cursores::descargar(&p)?.join("\n"));
            Ok(())
        }
        ["undo"] => cursores::volver().map(|t| println!("{t}")),
        _ => Err("gea cursor <list|use NOMBRE|get PROYECTO [PAQUETE]|undo>".into()),
    }
}

fn cmd_desktop(a: &[String]) -> Result<(), String> {
    match a.first().map(String::as_str) {
        Some("on") => {
            // Al iniciar sesión la opción ya está guardada: solo hay que mostrarlos.
            if decoracion::cargar_ajustes(&decoracion::ruta_ajustes()).iconos_escritorio {
                escritorio::mostrar()
            } else {
                escritorio::activar(true)
            }
        }
        Some("off") => escritorio::activar(false),
        Some("list") => {
            let l = escritorio::listar(&escritorio::carpeta(), idioma::idioma_interfaz().codigo());
            println!("{}", serde_json::to_string(&l).map_err(|e| e.to_string())?);
            Ok(())
        }
        Some("mkdir") if a.len() == 2 => escritorio::crear_carpeta(&escritorio::carpeta(), &a[1]),
        Some("open") => std::process::Command::new("gio")
            .arg("open")
            .arg(escritorio::carpeta())
            .status()
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Some("touch") if a.len() == 2 => {
            println!(
                "{}",
                escritorio::crear_documento(&escritorio::carpeta(), &a[1])?
            );
            Ok(())
        }
        Some("move") if a.len() == 3 => escritorio::meter(
            &escritorio::carpeta(),
            Path::new(&a[1]),
            Path::new(&a[2]),
        ),
        Some("places") if a.len() == 1 => {
            println!("{}", escritorio::sitios());
            Ok(())
        }
        Some("places") if a.len() == 2 => escritorio::guardar_sitios(&a[1]),
        Some("rename") if a.len() == 3 => escritorio::renombrar(
            &escritorio::carpeta(),
            Path::new(&a[1]),
            &a[2],
            idioma::idioma_interfaz().codigo(),
        ),
        Some("margin") if a.len() == 2 => {
            let ruta = decoracion::ruta_ajustes();
            let mut d = decoracion::cargar_ajustes(&ruta);
            d.iconos_margen = a[1]
                .parse()
                .ok()
                .filter(|m| *m <= 2000)
                .ok_or("gea desktop margin <0-2000>")?;
            decoracion::guardar_ajustes(&ruta, &d)?;
            if d.iconos_escritorio {
                escritorio::mostrar()
            } else {
                Ok(())
            }
        }
        _ => Err("gea desktop <on|off|list|mkdir NOMBRE|touch NOMBRE|move RUTA CARPETA|places [JSON]|rename RUTA NOMBRE|margin PÍXELES>".into()),
    }
}

fn cmd_panic(es: bool) -> Result<(), String> {
    let r = rollback::revertir_ahora()?;
    if es {
        let origen = if r.origen_pendiente {
            "pendiente (pending.json)"
        } else {
            "más reciente en copias/"
        };
        println!(
            "Rescate completado: copia '{}' ({origen}) restaurada en {}.",
            r.copia_id,
            r.destino.display()
        );
        if let Some(aviso) = r.aviso_recarga {
            eprintln!("Aviso al recargar compositor: {aviso}");
        }
    } else {
        let origen = if r.origen_pendiente {
            "pending (pending.json)"
        } else {
            "latest in backups"
        };
        println!(
            "Recovery complete: backup '{}' ({origen}) restored to {}.",
            r.copia_id,
            r.destino.display()
        );
        if let Some(aviso) = r.aviso_recarga {
            eprintln!("Compositor reload warning: {aviso}");
        }
    }
    Ok(())
}

fn cmd_watchdog(copia_id: &str, segundos: u64, es: bool) -> Result<(), String> {
    match rollback::ejecutar_watchdog(copia_id, segundos)? {
        rollback::EstadoWatchdog::Confirmado => Ok(()),
        rollback::EstadoWatchdog::Revertido(id) => {
            if es {
                println!("Auto-rollback ejecutado para '{id}'.");
            } else {
                println!("Auto-rollback executed for '{id}'.");
            }
            Ok(())
        }
    }
}

fn cmd_install(args: &[String], es: bool) -> Result<(), String> {
    let Some(id) = args.first() else {
        return Err(if es {
            "uso: gea install <id> [--aplicar] [--hardware | --sin-hardware] [--auto-rollback] | --deshacer <copia>".into()
        } else {
            "usage: gea install <id> [--apply] [--hardware | --no-hardware] [--auto-rollback] | --undo <backup>".into()
        });
    };
    if !rollback::copia_id_seguro(id) {
        return Err(format!("ID inválido / invalid ID: {id}"));
    }
    let datos = biblioteca::ruta_datos();
    let base = datos
        .parent()
        .ok_or("sin directorio de datos")?
        .to_path_buf();
    let repo = base.join("repos").join(id);
    if !repo.is_dir() {
        return Err(if es {
            format!(
                "No está descargado: {}. Usa antes `gea import`.",
                repo.display()
            )
        } else {
            format!(
                "Not downloaded: {}. Run `gea import` first.",
                repo.display()
            )
        });
    }
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty() && Path::new(v).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("HOME not set")?;

    let mut plan = instalar::planificar(&repo, &config)?;
    if let Some(i) = args.iter().position(|a| a == "--carpetas" || a == "--dirs") {
        if let Some(lista) = args.get(i + 1) {
            let elegidas: Vec<String> = lista.split(',').map(|x| x.trim().to_string()).collect();
            instalar::incluir(&mut plan, &elegidas, &config);
        }
    }
    for p in &plan.pasos {
        let marca = if p.reemplaza {
            if es {
                "REEMPLAZA (copia)"
            } else {
                "REPLACE (backup)"
            }
        } else if es {
            "nuevo"
        } else {
            "new"
        };
        println!(
            "  {} -> {} [{marca}]",
            p.origen.display(),
            p.destino.display()
        );
    }
    if let Some(i) = args.iter().position(|a| a == "--deshacer" || a == "--undo") {
        let copia = args
            .get(i + 1)
            .ok_or("Missing backup path / Falta carpeta de copia")?;
        instalar::deshacer(Path::new(copia), &config)?;
        println!("{}", if es { "Deshecho." } else { "Reverted." });
        return Ok(());
    }
    let aplicar = args.iter().any(|a| a == "--aplicar" || a == "--apply");
    if !aplicar {
        println!(
            "{}",
            if es {
                "SIMULACIÓN: no se cambió nada. Añade --aplicar para instalar."
            } else {
                "DRY RUN: nothing changed. Add --apply to install."
            }
        );
        return Ok(());
    }
    if juego::hay_juego() {
        println!(
            "{}",
            if es {
                "POSPUESTO: hay un juego abierto."
            } else {
                "DEFERRED: a game is currently running."
            }
        );
        return Ok(());
    }
    let sello = rollback::ahora_unix();
    let copia_id = format!("{id}-{sello}");
    let copia = base.join("copias").join(&copia_id);
    let usar_hw = args.iter().any(|a| a == "--hardware")
        && !args
            .iter()
            .any(|a| a == "--sin-hardware" || a == "--no-hardware");
    let auto_rb = args.iter().any(|a| a == "--auto-rollback");
    let dir_hw = hardware::dir_hardware();
    if usar_hw {
        let _ = hardware::capturar_hardware(&config, &dir_hw, false);
    }
    let (c, avisos) = crate::capa_personal::aplicar(
        &repo,
        &mut plan,
        &copia,
        usar_hw.then_some(dir_hw.as_path()),
    )?;
    for a in avisos {
        println!("· {a}");
    }
    println!(
        "{}: {}",
        if es {
            "Instalado. Copia en"
        } else {
            "Installed. Backup at"
        },
        c.display()
    );
    if auto_rb {
        let plat = plan
            .plataformas
            .first()
            .map(|p| p.nombre)
            .unwrap_or("desconocida");
        let (pend, aviso) = rollback::iniciar_transaccion(
            &copia_id,
            plat,
            &config,
            rollback::SEGUNDOS_POR_DEFECTO,
        )?;
        println!(
            "{}",
            if es {
                format!(
                    "Auto-rollback activo (vence {}). Rescate: gea panic",
                    pend.expira_unix
                )
            } else {
                format!(
                    "Auto-rollback active (expires {}). Recovery: gea panic",
                    pend.expira_unix
                )
            }
        );
        if let Some(a) = aviso {
            eprintln!("{a}");
        }
    }
    Ok(())
}

fn cmd_import(args: &[String], es: bool) -> Result<(), String> {
    let url = args.first().ok_or(if es {
        "uso: gea import <URL pública de GitHub, GitLab o Codeberg>"
    } else {
        "usage: gea import <public GitHub, GitLab or Codeberg URL>"
    })?;
    let ruta = biblioteca::ruta_datos();
    let mut lib = biblioteca::cargar(&ruta)?;
    let (id, nombre) = {
        let e = lib.anadir_url(url)?;
        (e.id.clone(), e.nombre.clone())
    };
    let destino = ruta
        .parent()
        .ok_or("sin directorio")?
        .join("repos")
        .join(&id);
    importar::clonar(url, &destino)?;
    let inf = importar::analizar(&destino, false);
    biblioteca::guardar(&ruta, &lib)?;
    println!("{nombre} ({id}) — format: {}", inf.formato);
    for d in detectar_plataformas(&destino) {
        println!(
            "  {} ({}) — {}",
            d.nombre,
            d.carpeta.display(),
            if sesion_instalada(d.nombre) {
                if es {
                    "instalada"
                } else {
                    "installed"
                }
            } else if es {
                "no instalada"
            } else {
                "not installed"
            }
        );
    }
    Ok(())
}

fn cmd_rotate(args: &[String], es: bool) -> Result<(), String> {
    let aplicar = args.iter().any(|a| a == "--aplicar" || a == "--apply");
    let ignorar_juego = args
        .iter()
        .any(|a| a == "--ignorar-juego" || a == "--ignore-game");
    if aplicar && ignorar_juego {
        return Err(if es {
            "--ignorar-juego no se admite con --aplicar".into()
        } else {
            "--ignore-game cannot be combined with --apply".into()
        });
    }
    let ruta = biblioteca::ruta_datos();
    let mut lib = biblioteca::cargar(&ruta)?;
    let hay_juego = !ignorar_juego && juego::hay_juego();
    match decidir(&lib, hay_juego) {
        Decision::Pospuesto => {
            println!(
                "{}",
                if es {
                    "POSPUESTO: hay un juego abierto."
                } else {
                    "DEFERRED: a game is running."
                }
            );
            Ok(())
        }
        Decision::SinCandidatos => {
            println!(
                "{}",
                if es {
                    "SIN CANDIDATOS verificados."
                } else {
                    "NO verified candidates."
                }
            );
            Ok(())
        }
        Decision::Cambiar(e) => {
            let perfil = e.perfil.clone().ok_or_else(|| {
                if es {
                    "sin perfil".to_string()
                } else {
                    "missing profile".to_string()
                }
            })?;
            let script = std::env::var("HOME")
                .map(|h| format!("{h}/dotfiles-perfiles/cambiar-perfil.sh"))
                .unwrap_or_default();
            let mut cmd = Command::new("bash");
            cmd.arg(&script);
            if !aplicar {
                cmd.arg("--simular");
            }
            cmd.arg(&perfil);
            let status = cmd.status().map_err(|err| err.to_string())?;
            if status.success() {
                if aplicar {
                    lib.ultimo = Some(e.id);
                    biblioteca::guardar(&ruta, &lib)?;
                }
                println!("{}", if es { "Correcto." } else { "OK." });
                Ok(())
            } else {
                Err(format!("cambiar-perfil.sh: {status}"))
            }
        }
    }
}

fn recoger_imagenes(dir: &Path, salida: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != ".git") {
                recoger_imagenes(&p, salida);
            }
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| matches!(x.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
        {
            salida.push(p);
        }
    }
}

fn cmd_colors(args: &[String], es: bool) -> Result<(), String> {
    let dir = args.first().ok_or(if es {
        "uso: gea colors <carpeta> [color]"
    } else {
        "usage: gea colors <dir> [color]"
    })?;
    let filtro = args
        .get(1)
        .map(|c| {
            Color::desde_nombre(c).ok_or_else(|| {
                if es {
                    format!("color desconocido: {c}")
                } else {
                    format!("unknown color: {c}")
                }
            })
        })
        .transpose()?;
    let mut lista = Vec::new();
    recoger_imagenes(Path::new(dir), &mut lista);
    lista.sort();
    let mut cuenta: HashMap<Color, usize> = HashMap::new();
    for p in &lista {
        if let Ok(c) = de_imagen(p) {
            *cuenta.entry(c).or_default() += 1;
            if Some(c) == filtro {
                println!("{}", p.display());
            }
        }
    }
    let mut v: Vec<_> = cuenta.into_iter().collect();
    v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (c, n) in v {
        eprintln!("  {c:?}: {n}");
    }
    Ok(())
}

fn cmd_shells(args: &[String], es: bool) -> Result<(), String> {
    let actual = catalogo::compositor_actual();
    let todos = args.iter().any(|a| a == "--todos" || a == "--all");
    let shells = catalogo::cargar();
    if let Some(id) = args.iter().find(|a| !a.starts_with("--")) {
        let s = catalogo::buscar(&shells, id).ok_or_else(|| {
            if es {
                format!("shell desconocido: {id}")
            } else {
                format!("unknown shell: {id}")
            }
        })?;
        println!("{} — {}", s.nombre, catalogo::a_candidato(&s).url);
        println!(
            "{}: {} ({})",
            if es { "Motor" } else { "Engine" },
            s.motor,
            if catalogo::motor_listo(&s) {
                if es {
                    "listo"
                } else {
                    "ready"
                }
            } else if es {
                "no instalado"
            } else {
                "missing"
            }
        );
        println!(
            "{}: {}",
            if es { "Compositores" } else { "Compositors" },
            s.compositores.join(", ")
        );
        if !s.instalar.is_empty() {
            println!(
                "{}: {}",
                if es { "Instalar" } else { "Install" },
                s.instalar
            );
        }
        if let Some(n) = &s.nota_compatibilidad {
            println!("{}: {n}", if es { "Nota" } else { "Note" });
        }
        return Ok(());
    }
    println!(
        "{}: {}",
        if es {
            "Tu compositor"
        } else {
            "Detected compositor"
        },
        actual.unwrap_or("none")
    );
    for s in &shells {
        if !todos && !catalogo::compatible(s, actual) {
            continue;
        }
        println!("  {:<16} {:<26} {:<11}", s.id, s.nombre, s.motor);
    }
    Ok(())
}

fn cmd_window(args: &[String], es: bool) -> Result<(), String> {
    match args {
        [dir, lado] if matches!(lado.as_str(), "izquierda" | "left" | "derecha" | "right") => {
            ventanas::mover_monitor(dir, matches!(lado.as_str(), "derecha" | "right"))?;
            println!("ok");
            Ok(())
        }
        _ => Err(if es {
            "uso: gea window <0xDIR> izquierda|derecha".into()
        } else {
            "usage: gea window <0xADDR> left|right".into()
        }),
    }
}

fn cmd_components(args: &[String], es: bool) -> Result<(), String> {
    let mut l = if es { Idioma::Es } else { Idioma::En };
    let mut ruta = None;
    let mut sesion = false;
    let mut json = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--lang" => {
                let code = it.next().ok_or("--lang es|en|pt|fr")?;
                l = Idioma::desde(code).ok_or("--lang es|en|pt|fr")?;
            }
            "--json" => json = true,
            "--session" => sesion = true,
            _ if !a.starts_with('-') && ruta.is_none() => ruta = Some(a.as_str()),
            _ => return Err(format!("unexpected arg: {a}")),
        }
    }
    let r = match (sesion, ruta) {
        (true, None) => componentes::sesion(),
        (false, Some(p)) => componentes::analizar(Path::new(p))?,
        _ => return Err("gea components <path> | --session".into()),
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
    } else {
        println!("{}", r.texto(l));
    }
    Ok(())
}

fn cmd_scan(args: &[String], _es: bool) -> Result<(), String> {
    if args.first().is_some_and(|a| a == "--importar-catalogo") {
        let p = args.get(1).ok_or("Missing catalog JSON path")?;
        let n = explorador::importar_archivo(Path::new(p))?;
        println!("{n}");
        return Ok(());
    }
    let fuente = args
        .iter()
        .position(|a| a == "--fuente" || a == "--source")
        .map(|i| {
            let id = args.get(i + 1).ok_or("Missing source")?;
            FUENTES
                .iter()
                .copied()
                .find(|f| f.id() == id)
                .ok_or("Unknown source")
        })
        .transpose()?;
    let categoria = args.first().filter(|a| !a.starts_with("--"));
    let r = if let Some(i) = args.iter().position(|a| a == "--buscar" || a == "--search") {
        explorador::buscar_texto(
            args.get(i + 1).ok_or("Missing search query")?,
            categoria.map(String::as_str),
            fuente,
        )?
    } else {
        explorador::actualizar(categoria.map(String::as_str), fuente)?
    };
    println!("{} new · {} queries", r.nuevos, r.consultadas);
    Ok(())
}

fn cmd_flatpak(args: &[String], es: bool) -> Result<(), String> {
    let url = args.first().ok_or(if es {
        "uso: gea flatpak https://flathub.org/apps/ID"
    } else {
        "usage: gea flatpak https://flathub.org/apps/ID"
    })?;
    let p = paquetes::revisar(url)?;
    println!("{}\n{}\n{}", p.id, p.referencia, p.metadatos);
    Ok(())
}

fn cmd_translate(args: &[String], es: bool) -> Result<(), String> {
    let dir = args.first().filter(|a| !a.starts_with("--")).ok_or(if es {
        "uso: gea translate <dir> [--aplicar] [--lang es|en]"
    } else {
        "usage: gea translate <dir> [--apply] [--lang es|en]"
    })?;
    let aplicar = args.iter().any(|a| a == "--aplicar" || a == "--apply");
    let usar_ia = args.iter().any(|a| a == "--ia" || a == "--ai");
    let max_frases = args
        .iter()
        .position(|a| a == "--max")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<usize>().ok());
    let destino = args
        .iter()
        .position(|a| a == "--lang" || a == "--idioma")
        .and_then(|i| args.get(i + 1))
        .map(|s| {
            if s.eq_ignore_ascii_case("en") {
                traductor::IdiomaDestino::En
            } else {
                traductor::IdiomaDestino::Es
            }
        })
        .unwrap_or(if es {
            traductor::IdiomaDestino::Es
        } else {
            traductor::IdiomaDestino::En
        });
    let ruta = Path::new(dir);
    let inf = traductor::escanear_directorio(ruta, destino);
    if es {
        println!(
            "Archivos: {} · Textos detectados: {} ({} con glosario offline, {} pendientes de IA local)",
            inf.archivos_escaneados,
            inf.hallazgos.len(),
            inf.traducibles,
            inf.pendientes_ia
        );
    } else {
        println!(
            "Files: {} · Strings found: {} ({} offline glossary, {} pending local AI)",
            inf.archivos_escaneados,
            inf.hallazgos.len(),
            inf.traducibles,
            inf.pendientes_ia
        );
    }
    for h in inf.hallazgos.iter().take(20) {
        if let Some(s) = &h.sugerencia {
            println!(
                "  {}:{}  \"{}\" -> \"{}\"",
                h.archivo.display(),
                h.linea,
                h.original,
                s
            );
        }
    }
    if aplicar {
        let n = traductor::aplicar_glosario_en_dir(ruta, destino)?;
        println!(
            "{}",
            if es {
                format!("Aplicados {n} reemplazos del glosario con respaldo .bak-trad.")
            } else {
                format!("Applied {n} glossary replacements with .bak-trad backups.")
            }
        );
    }
    if usar_ia {
        let n_ia = traductor::traducir_pendientes_con_ia(ruta, destino, max_frases)?;
        println!(
            "{}",
            if es {
                format!("Aplicados {n_ia} reemplazos con IA local (respaldo .bak-trad).")
            } else {
                format!("Applied {n_ia} local AI replacements (.bak-trad backups).")
            }
        );
    }
    if !aplicar && !usar_ia {
        println!(
            "{}",
            if es {
                "SIMULACIÓN: no se modificó nada. Añade --aplicar para traducir con respaldo."
            } else {
                "DRY RUN: nothing modified. Add --apply to translate with backups."
            }
        );
    }
    Ok(())
}

fn ejecutar_demo(args: &[String]) -> Result<(), String> {
    let id = args
        .first()
        .filter(|a| !a.starts_with('-'))
        .ok_or("uso: gea demo <id|carpeta> [--monitor M]")?;
    let monitor = args
        .iter()
        .position(|a| a == "--monitor")
        .and_then(|i| args.get(i + 1));
    let repo = if id.contains('/') {
        std::path::PathBuf::from(id)
    } else {
        crate::rutas::dir_datos().join("repos").join(id)
    };
    if !repo.is_dir() {
        return Err(format!("no existe {}", repo.display()));
    }
    let v = crate::vista_aislada::abrir(&repo, monitor.map(String::as_str))?;
    for a in &v.avisos {
        println!("· {a}");
    }
    while v.activa() {
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    Ok(())
}

fn ejecutar_guardar(nombre: &str) -> Result<(), String> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))
        .ok_or("HOME no está definido")?;
    let (p, _) = crate::perfiles::guardar_actual_en(
        &crate::perfiles::dir_perfiles(),
        &config,
        &crate::personalizacion::dir_personalizacion(),
        nombre,
        "",
        (Vec::new(), Vec::new()),
        true,
    )?;
    println!("{} ({})", p.nombre, p.id);
    for (m, f) in &p.fondos_monitor {
        println!("  {m}: {f}");
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parsea_subcomandos_y_flags() {
        assert_eq!(
            parsear_args(&v(&[])).unwrap(),
            AccionCli::Gui {
                smoke: false,
                preview: false
            }
        );
        assert_eq!(
            parsear_args(&v(&["--smoke"])).unwrap(),
            AccionCli::Gui {
                smoke: true,
                preview: false
            }
        );
        assert_eq!(parsear_args(&v(&["--help"])).unwrap(), AccionCli::Ayuda);
        assert_eq!(
            parsear_args(&v(&["--version"])).unwrap(),
            AccionCli::Version
        );
        assert_eq!(parsear_args(&v(&["panic"])).unwrap(), AccionCli::Panic);
        assert_eq!(
            parsear_args(&v(&["--watchdog", "copia-1", "--segundos", "45"])).unwrap(),
            AccionCli::Watchdog {
                copia_id: "copia-1".into(),
                segundos: 45
            }
        );
        assert!(matches!(
            parsear_args(&v(&["install", "demo"])),
            Ok(AccionCli::Install(_))
        ));
        assert!(matches!(
            parsear_args(&v(&["instalar", "demo"])),
            Ok(AccionCli::Install(_))
        ));
        assert!(matches!(
            parsear_args(&v(&["shells", "--all"])),
            Ok(AccionCli::Shells(_))
        ));
        assert!(matches!(
            parsear_args(&v(&["window", "0x123", "left"])),
            Ok(AccionCli::Window(_))
        ));
        assert!(matches!(parsear_args(&v(&["pause"])), Ok(AccionCli::Pause)));
        assert!(matches!(
            parsear_args(&v(&["translate", "/tmp"])),
            Ok(AccionCli::Translate(_))
        ));
        assert!(matches!(
            parsear_args(&v(&["traducir", "/tmp", "--aplicar"])),
            Ok(AccionCli::Translate(_))
        ));
    }

    #[test]
    fn rechaza_subcomandos_o_watchdog_invalidos() {
        assert!(parsear_args(&v(&["no-existe"])).is_err());
        assert!(parsear_args(&v(&["--watchdog"])).is_err());
        assert!(parsear_args(&v(&["--watchdog", "../escape"])).is_err());
        assert!(parsear_args(&v(&["--watchdog", "ok", "--segundos", "abc"])).is_err());
    }

    #[test]
    fn textos_ayuda_en_y_es() {
        assert!(texto_ayuda(true).contains("SUBCOMANDOS:"));
        assert!(texto_ayuda(false).contains("SUBCOMMANDS:"));
    }
}
