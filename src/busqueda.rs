//! Botón «Recargar» por tipo: escritorios, widgets o fondos.
//!
//! Une `buscar` (la consulta y el orden) con `descubrir` (la página siguiente de GitHub).
//! La petición de red la pone quien llama, así las pruebas no tocan internet.

use crate::biblioteca::Biblioteca;
use crate::buscar::{self, Tipo};
use crate::descubrir::{Candidato, Descubridor};

pub struct Busqueda {
    tipo: Tipo,
    shell: Option<String>,
    descubridor: Descubridor,
}

impl Busqueda {
    pub fn nuevo(
        tipo: Tipo,
        tema: Option<&str>,
        color: Option<&str>,
        shell: Option<&str>,
    ) -> Result<Self, String> {
        let consulta = buscar::consulta(tipo, tema, color, shell);
        let descubridor = Descubridor::nuevo(&consulta)?;
        Ok(Self {
            tipo,
            shell: shell.map(String::from),
            descubridor,
        })
    }

    pub fn tipo(&self) -> Tipo {
        self.tipo
    }

    /// Trae la página siguiente, descarta lo ya visto o instalado y ordena por relevancia.
    pub fn recargar<F>(&mut self, lib: &Biblioteca, buscar_url: F) -> Result<Vec<Candidato>, String>
    where
        F: FnOnce(&str) -> Result<String, String>,
    {
        let nuevos = self.descubridor.recargar(lib, buscar_url)?;
        Ok(buscar::ordenar(nuevos, self.shell.as_deref()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::biblioteca::Entrada;

    const RESPUESTA: &str = r#"{"items":[
        {"full_name":"x/noctalia-widgets","html_url":"https://github.com/x/noctalia-widgets",
         "description":"widgets para noctalia","stargazers_count":50,"archived":false,
         "license":{"spdx_id":"MIT"}},
        {"full_name":"y/archivado","html_url":"https://github.com/y/archivado",
         "description":"viejo","stargazers_count":900,"archived":true,"license":null},
        {"full_name":"z/otro","html_url":"https://github.com/z/otro",
         "description":"otro widget","stargazers_count":5,"archived":false,"license":null}
    ]}"#;

    #[test]
    fn filtra_archivados_y_ordena_con_el_shell_activo() {
        let mut b = Busqueda::nuevo(Tipo::Widgets, None, None, Some("noctalia")).unwrap();
        let lib = Biblioteca::default();
        let r = b.recargar(&lib, |_| Ok(RESPUESTA.to_string())).unwrap();
        assert_eq!(r.len(), 2, "el archivado no debe aparecer");
        assert_eq!(r[0].nombre_completo, "x/noctalia-widgets");
    }

    #[test]
    fn la_segunda_recarga_no_repite_lo_visto() {
        let mut b = Busqueda::nuevo(Tipo::Fondos, None, Some("yellow"), None).unwrap();
        let lib = Biblioteca::default();
        let primera = b.recargar(&lib, |_| Ok(RESPUESTA.to_string())).unwrap();
        assert_eq!(primera.len(), 2);
        let segunda = b.recargar(&lib, |_| Ok(RESPUESTA.to_string())).unwrap();
        assert!(segunda.is_empty());
    }

    #[test]
    fn lo_que_ya_esta_en_la_biblioteca_no_se_ofrece() {
        let mut b = Busqueda::nuevo(Tipo::Dotfiles, None, None, None).unwrap();
        let mut lib = Biblioteca::default();
        lib.entradas.push(Entrada {
            id: "x-noctalia-widgets".into(),
            nombre: "x/noctalia-widgets".into(),
            url: "https://github.com/x/noctalia-widgets".into(),
            perfil: None,
            verificado: false,
            favorito: false,
        });
        let r = b.recargar(&lib, |_| Ok(RESPUESTA.to_string())).unwrap();
        assert!(r.iter().all(|c| c.id != "x-noctalia-widgets"));
    }

    #[test]
    fn una_consulta_valida_se_crea() {
        assert!(Busqueda::nuevo(Tipo::Fondos, None, None, None).is_ok());
    }
}
