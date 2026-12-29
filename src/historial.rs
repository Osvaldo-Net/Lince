//! Registro de conexiones y desconexiones.
use crate::{config::HISTORIAL_DIAS, db::Db, escaner::Dispositivo};
use rusqlite::params;
use std::collections::HashMap;

const ESCANEOS_PARA_DESCONECTAR: u32 = 2;

#[derive(Default)]
pub struct Historial {
    anterior: HashMap<String, Dispositivo>,
    ausencias: HashMap<String, u32>,
}

impl Historial {
    /// Eventos que produce un escaneo: (dispositivo, "conectado" | "desconectado").
    fn eventos(&mut self, actuales: &[Dispositivo]) -> Vec<(Dispositivo, &'static str)> {
        let mut eventos: Vec<_> = actuales
            .iter()
            .filter(|d| !self.anterior.contains_key(&d.mac))
            .map(|d| (d.clone(), "conectado"))
            .collect();
        let mut estado: HashMap<String, Dispositivo> =
            actuales.iter().map(|d| (d.mac.clone(), d.clone())).collect();
        // Solo se da por desconectado tras faltar en varios escaneos seguidos:
        // un único fallo de nmap/ARP es habitual.
        for (mac, d) in &self.anterior {
            if estado.contains_key(mac) {
                continue;
            }
            let n = self.ausencias.entry(mac.clone()).or_insert(0);
            *n += 1;
            if *n >= ESCANEOS_PARA_DESCONECTAR {
                eventos.push((d.clone(), "desconectado"));
                self.ausencias.remove(mac);
            } else {
                estado.insert(mac.clone(), d.clone());
            }
        }
        for d in actuales {
            self.ausencias.remove(&d.mac);
        }
        self.anterior = estado;
        eventos
    }

    pub fn guardar(&mut self, db: &Db, actuales: &[Dispositivo], ahora: f64) -> rusqlite::Result<()> {
        let eventos = self.eventos(actuales);
        if eventos.is_empty() {
            return Ok(());
        }
        let mut c = db.conectar()?;
        let t = c.transaction()?;
        for (d, evento) in eventos {
            t.execute(
                "INSERT INTO historial_dispositivos(mac,ip,fabricante,confiable,nombre,visto_en,evento) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![d.mac, d.ip, d.fabricante, d.confiable, d.nombre, ahora, evento],
            )?;
        }
        t.execute(
            "DELETE FROM historial_dispositivos WHERE visto_en<?1",
            [ahora - (HISTORIAL_DIAS * 86400) as f64],
        )?;
        t.commit()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(mac: &str) -> Dispositivo {
        Dispositivo { ip: "1".into(), mac: mac.into(), fabricante: "f".into(), confiable: false, nombre: None, icono: None, visto_desde: 0 }
    }

    #[test]
    fn desconexion_tras_dos_ausencias() {
        let mut h = Historial::default();
        assert_eq!(h.eventos(&[d("a")]).len(), 1);
        assert!(h.eventos(&[]).is_empty());
        assert!(h.eventos(&[d("a")]).is_empty()); // volvió: no hay reconexión falsa
        assert!(h.eventos(&[]).is_empty());
        assert_eq!(h.eventos(&[])[0].1, "desconectado");
        assert_eq!(h.eventos(&[d("a")])[0].1, "conectado");
    }
}
