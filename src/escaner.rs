//! Escaneo de la red y caché del último resultado.
use crate::{historial::Historial, red, registro, sesion::ahora, avisos, Estado};
use serde::Serialize;
use std::{collections::HashMap, sync::RwLock, time::Duration};
use tokio::sync::Mutex;

#[derive(Clone, Serialize)]
pub struct Dispositivo {
    pub ip: String,
    pub mac: String,
    pub fabricante: String,
    pub confiable: bool,
    pub nombre: Option<String>,
    /// Elegido por el usuario; si falta, el navegador sugiere uno por fabricante.
    pub icono: Option<String>,
    /// Primera detección, en segundos Unix.
    pub visto_desde: i64,
}

#[derive(Default)]
pub struct Escaner {
    cache: RwLock<Vec<Dispositivo>>,
    /// Evita dos escaneos a la vez (automático y manual) y protege el historial.
    escaneo: Mutex<Historial>,
}

impl Escaner {
    pub fn leer(&self) -> Vec<Dispositivo> {
        self.cache.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Cambia un dispositivo de la caché sin lanzar un escaneo completo.
    pub fn modificar(&self, mac: &str, cambio: impl Fn(&mut Dispositivo)) {
        let mut c = self.cache.write().unwrap_or_else(|e| e.into_inner());
        c.iter_mut().filter(|d| d.mac == mac).for_each(cambio);
    }
}

pub fn mac_valida(mac: &str) -> bool {
    let partes: Vec<&str> = mac.split(':').collect();
    partes.len() == 6
        && partes.iter().all(|p| p.len() == 2 && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn oui(mac: &str) -> String {
    mac.replace(':', "").chars().take(6).collect::<String>().to_uppercase()
}

/// El fabricante ya consultado alguna vez, sin salir a internet.
pub fn fabricante_guardado(app: &Estado, mac: &str) -> Option<String> {
    app.db.fabricante(&oui(mac))
}

pub async fn fabricante(app: &Estado, mac: &str) -> String {
    let oui = oui(mac);
    if let Some(f) = app.db.fabricante(&oui) {
        return f;
    }
    let consulta = async {
        let r = app.http.get(format!("https://api.maclookup.app/v2/macs/{mac}")).send().await.ok()?;
        let json: serde_json::Value = serde_json::from_slice(&r.bytes().await.ok()?).ok()?;
        json["company"].as_str().filter(|c| !c.is_empty()).map(String::from)
    };
    match consulta.await {
        Some(f) => {
            let _ = app.db.guardar_fabricante(&oui, &f);
            f
        }
        None => "Desconocido".into(),
    }
}

/// Lista de (interfaz, red). Interfaz None = elección automática.
async fn redes_a_escanear(app: &Estado) -> Vec<(Option<String>, String)> {
    let elegidas = app.db.interfaces_elegidas();
    if elegidas.is_empty() {
        return red::red_local().map(|r| vec![(None, r)]).unwrap_or_default();
    }
    let redes: Vec<_> = red::listar_interfaces()
        .await
        .into_iter()
        .filter(|i| elegidas.contains(&i.nombre))
        .map(|i| (Some(i.nombre), i.red))
        .collect();
    let faltan: Vec<&str> = elegidas
        .iter()
        .filter(|n| !redes.iter().any(|(i, _)| i.as_deref() == Some(n.as_str())))
        .map(String::as_str)
        .collect();
    if !faltan.is_empty() {
        registro::aviso(&format!("Interfaces no disponibles: {}", faltan.join(", ")));
    }
    redes
}

/// None si no se pudo escanear ninguna red (ninguna disponible o nmap falló).
async fn escanear(app: &Estado) -> Option<Vec<Dispositivo>> {
    let ahora = ahora();
    let confiables = app.db.confiables().unwrap_or_default();
    let redes = redes_a_escanear(app).await;

    let mut resultados = Vec::new();
    for (interfaz, r) in redes {
        if let Some(hosts) = red::nmap_hosts(interfaz.as_deref(), &r).await {
            resultados.push((interfaz, hosts));
        }
    }
    if resultados.is_empty() {
        return None;
    }

    let arp = red::leer_arp().await;
    let por_ip: HashMap<&String, &String> = arp.iter().map(|((_, ip), mac)| (ip, mac)).collect();
    // Un equipo visible en dos interfaces cuenta una vez.
    let mut encontrados: Vec<(String, String)> = Vec::new();
    for (interfaz, hosts) in &resultados {
        for (ip, mac) in hosts {
            let mac = mac.clone().or_else(|| match interfaz {
                Some(i) => arp.get(&(i.clone(), ip.clone())).cloned(),
                None => por_ip.get(ip).map(|m| m.to_string()),
            });
            if let Some(mac) = mac {
                if !encontrados.iter().any(|(m, _)| *m == mac) {
                    encontrados.push((mac, ip.clone()));
                }
            }
        }
    }

    let mut dispositivos = Vec::new();
    for (mac, ip) in encontrados {
        let fab = fabricante(app, &mac).await;
        let confiable = confiables.contains(&mac);
        let nombre = app.db.nombre(&mac);
        if !confiable {
            avisar(app, &mac, &ip, &fab, ahora).await;
        }
        let icono = app.db.icono(&mac);
        let visto_desde = app.db.visto_desde(&mac, ahora).unwrap_or(ahora) as i64;
        dispositivos.push(Dispositivo { ip, mac, fabricante: fab, confiable, nombre, icono, visto_desde });
    }
    Some(dispositivos)
}

/// Alerta a la tercera detección de un dispositivo no confiable.
async fn avisar(app: &Estado, mac: &str, ip: &str, fab: &str, ahora: f64) {
    let resultado = async {
        let Some((veces, notificado)) = app.db.deteccion(mac)? else {
            return app.db.guardar_deteccion(mac, 1, false, ahora);
        };
        let veces = veces + 1;
        app.db.guardar_deteccion(mac, veces, notificado, ahora)?;
        if veces >= 3 && !notificado && avisos::alertar(app, mac, ip, fab).await {
            app.db.guardar_deteccion(mac, veces, true, ahora)?;
        }
        Ok::<_, rusqlite::Error>(())
    };
    if let Err(e) = resultado.await {
        registro::error(&format!("Error guardando la detección: {e}"));
    }
}

/// Escanea la red. Devuelve false si falló (se conserva el último resultado).
pub async fn actualizar(app: &Estado) -> bool {
    let mut historial = app.escaner.escaneo.lock().await;
    let Some(resultado) = escanear(app).await else { return false };
    if let Err(e) = historial.guardar(&app.db, &resultado, ahora()) {
        registro::error(&format!("Error guardando historial: {e}"));
    }
    *app.escaner.cache.write().unwrap_or_else(|e| e.into_inner()) = resultado;
    true
}

pub async fn en_segundo_plano(app: Estado) {
    loop {
        // En una tarea propia: si un escaneo entra en pánico, el bucle sigue.
        let tarea = app.clone();
        if let Err(e) = tokio::spawn(async move { actualizar(&tarea).await }).await {
            registro::error(&format!("Error en escaneo background: {e}"));
        }
        tokio::time::sleep(Duration::from_secs(app.db.intervalo())).await;
    }
}
