//! Límite de peticiones por IP, en memoria y con ventana fija.
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

/// (máximo de peticiones, segundos de la ventana)
pub type Regla = (u32, u64);

/// (ruta, IP, segundos de la ventana) -> (inicio, peticiones)
type Ventanas = HashMap<(&'static str, IpAddr, u64), (Instant, u32)>;

#[derive(Default)]
pub struct Limites {
    ventanas: Mutex<Ventanas>,
}

impl Limites {
    /// Cuenta la petición y dice si todavía está dentro de todas las reglas.
    pub fn permitir(&self, ruta: &'static str, ip: IpAddr, reglas: &[Regla]) -> bool {
        let ahora = Instant::now();
        let Ok(mut v) = self.ventanas.lock() else { return false };
        if v.len() > 10_000 {
            v.retain(|k, (inicio, _)| ahora.duration_since(*inicio) < Duration::from_secs(k.2));
        }
        let mut ok = true;
        for &(maximo, segundos) in reglas {
            let e = v.entry((ruta, ip, segundos)).or_insert((ahora, 0));
            if ahora.duration_since(e.0) >= Duration::from_secs(segundos) {
                *e = (ahora, 0);
            }
            if e.1 >= maximo {
                ok = false;
            } else {
                e.1 += 1;
            }
        }
        ok
    }
}
