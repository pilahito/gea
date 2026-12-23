//! Inventario de dotfiles: solo lee el repositorio, no ejecuta scripts ni instala nada.
use crate::{instalar, motor, plataforma};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn informe(repo: &Path) -> Result<String, String> {
    if !repo.is_dir() {
        return Err("Selecciona una carpeta existente".into());
    }
    let plataformas = plataforma::detectar_plataformas(repo);
    let motores = motor::detectar_motores(repo);
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let destino = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or(home.join(".config"));
    let mut res = vec![
        format!("Carpeta: {}", repo.display()),
        "Solo análisis: no se ejecuta ni instala ningún archivo.".into(),
    ];
    for p in &plataformas {
        res.push(format!(
            "Compositor: {} · {}",
            p.nombre,
            if plataforma::sesion_instalada(p.nombre) {
                "instalado"
            } else {
                "no detectado"
            }
        ));
    }
    for m in &motores {
        res.push(format!(
            "Shell: {} · {}",
            m.nombre,
            if motor::motor_instalado(m.nombre) {
                "motor instalado"
            } else {
                "motor no detectado"
            }
        ));
    }
    for (p, c) in crate::complementos::detectar(repo) {
        res.push(format!(
            "Complemento: {} · {} (sin activar)",
            c.nombre(),
            p.display()
        ));
    }
    if let Ok(c) = crate::componentes::analizar(repo) {
        let l = crate::idioma::Idioma::desde(&crate::idioma::cargar_ajustes().idioma)
            .unwrap_or_default();
        res.push(c.texto(l));
        if c.formato_chezmoi {
            res.push("Plan bloqueado: materializa las plantillas en un directorio aislado y revisa sus scripts antes de aplicar.".into());
            return Ok(res.join("\n"));
        }
    }
    match instalar::planificar(repo, &destino).or_else(|_| {
        crate::complementos::datos_usuario().and_then(|d| crate::complementos::planificar(repo, &d))
    }) {
        Ok(plan) => {
            res.push("\nPlan de copia (simulación):".into());
            for p in plan.pasos {
                res.push(format!(
                    "{} → {} {}",
                    p.origen.display(),
                    p.destino.display(),
                    if p.reemplaza {
                        "[copia necesaria]"
                    } else {
                        "[nuevo]"
                    }
                ));
            }
            for d in plan.dudosas {
                res.push(format!("Sin reconocer, no seleccionado: {d}"));
            }
            for d in plan.de_sistema {
                res.push(format!("No se instala automáticamente: {d}"));
            }
        }
        Err(_) => {
            res.push("\nFormato no reconocido. Puede guardarse y analizarse, pero no se aplicará automáticamente.".into());
            let mut entradas = fs::read_dir(repo)
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .collect::<Vec<_>>();
            entradas.sort();
            for n in entradas.iter().filter(|n| *n != ".git").take(60) {
                res.push(format!("• {}", n.to_string_lossy()));
            }
        }
    }
    Ok(res.join("\n"))
}

pub fn importar_url(url: &str) -> Result<String, String> {
    if crate::origen::repositorio(url).is_err() {
        let e = crate::galeria::guardar_url(url, true)?;
        return Ok(format!("Publicación guardada: {}. Esta fuente requiere su propio instalador; Gea no ejecutará código ni descargará archivos arbitrarios.",e.url));
    }
    let entrada = crate::galeria::descargar(url)?;
    informe(&crate::galeria::repo(&entrada)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carpeta_desconocida_es_solo_inventario() {
        let repo = std::env::temp_dir().join(format!("gea-inspeccion-{}", std::process::id()));
        fs::create_dir_all(&repo).unwrap();
        let script = repo.join("install.sh");
        fs::write(&script, "exit 42").unwrap();
        let r = informe(&repo).unwrap();
        assert!(r.contains("Formato no reconocido"));
        assert!(r.contains("install.sh"));
        assert_eq!(fs::read_to_string(script).unwrap(), "exit 42");
        fs::remove_dir_all(repo).unwrap();
    }
}
