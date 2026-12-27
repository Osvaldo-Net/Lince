//! Interfaces de red, nmap y tabla ARP.
use crate::registro;
use serde::Serialize;
use std::{
    collections::HashMap,
    net::{Ipv4Addr, UdpSocket},
    time::Duration,
};
use tokio::process::Command;

/// Redes más grandes que /22 (1024 direcciones) se recortan para que nmap no expire.
const PREFIJO_MINIMO: u8 = 22;

#[derive(Serialize, Clone)]
pub struct Interfaz {
    pub nombre: String,
    pub ip: String,
    pub red: String,
}

/// Salida de un comando, o None si falla o tarda demasiado.
pub async fn ejecutar(programa: &str, args: &[&str], segundos: u64) -> Result<String, String> {
    let proceso = Command::new(programa).args(args).kill_on_drop(true).output();
    match tokio::time::timeout(Duration::from_secs(segundos), proceso).await {
        Err(_) => Err("timeout".into()),
        Ok(Err(e)) => Err(e.to_string()),
        Ok(Ok(o)) if !o.status.success() => Err(format!("{programa} terminó con {}", o.status)),
        Ok(Ok(o)) => Ok(String::from_utf8_lossy(&o.stdout).into_owned()),
    }
}

fn red_de(ip: Ipv4Addr, prefijo: u8) -> String {
    let mascara = u32::MAX.checked_shl(32 - u32::from(prefijo)).unwrap_or(0);
    format!("{}/{prefijo}", Ipv4Addr::from(u32::from(ip) & mascara))
}

fn interpretar_interfaces(json: &str) -> Vec<Interfaz> {
    let datos: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    let mut salida = Vec::new();
    for d in &datos {
        let nombre = d["ifname"].as_str().unwrap_or_default();
        if nombre == "lo" || nombre.starts_with("veth") {
            continue;
        }
        for a in d["addr_info"].as_array().into_iter().flatten() {
            let (Some("inet"), Some(local), Some(prefijo)) =
                (a["family"].as_str(), a["local"].as_str(), a["prefixlen"].as_u64())
            else {
                continue;
            };
            // Una dirección /32 (IP virtual, VPN) no tiene red que escanear.
            let Ok(ip) = local.parse::<Ipv4Addr>() else { continue };
            if prefijo >= 32 {
                continue;
            }
            salida.push(Interfaz {
                nombre: nombre.into(),
                ip: local.into(),
                red: red_de(ip, (prefijo as u8).max(PREFIJO_MINIMO)),
            });
        }
    }
    salida
}

/// Interfaces activas con IPv4, sin loopback ni los veth de Docker.
pub async fn listar_interfaces() -> Vec<Interfaz> {
    match ejecutar("ip", &["-j", "-4", "addr", "show", "up"], 10).await {
        Ok(s) => interpretar_interfaces(&s),
        Err(e) => {
            registro::aviso(&format!("No se pudieron listar las interfaces: {e}"));
            Vec::new()
        }
    }
}

/// La /24 de la interfaz con la ruta por defecto.
pub fn red_local() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(format!("{ip}/24")),
        _ => None,
    }
}

/// La MAC sale de la propia respuesta ARP que recibe nmap: el kernel no la
/// guarda en su tabla de vecinos si nunca habló con ese equipo, algo habitual
/// en las interfaces secundarias.
fn interpretar_nmap(salida: &str) -> Vec<(String, Option<String>)> {
    let mut hosts: Vec<(String, Option<String>)> = Vec::new();
    for linea in salida.lines() {
        if linea.starts_with("Nmap scan report for") {
            if let Some(ip) = linea.split_whitespace().last() {
                hosts.push((ip.to_string(), None));
            }
        } else if let Some(resto) = linea.strip_prefix("MAC Address:") {
            if let (Some(h), Some(mac)) = (hosts.last_mut(), resto.split_whitespace().next()) {
                h.1 = Some(mac.to_lowercase());
            }
        }
    }
    hosts
}

/// Equipos que responden en la red, o None si nmap falló.
pub async fn nmap_hosts(interfaz: Option<&str>, red: &str) -> Option<Vec<(String, Option<String>)>> {
    let mut args = vec!["-sn", "-PR", "-T3", "-n"];
    if let Some(i) = interfaz {
        args.extend(["-e", i]);
    }
    args.push(red);
    match ejecutar("nmap", &args, 60).await {
        Ok(s) => Some(interpretar_nmap(&s)),
        Err(e) => {
            registro::error(&format!("Error en nmap escaneando {red}: {e}"));
            None
        }
    }
}

fn interpretar_arp(salida: &str) -> HashMap<(String, String), String> {
    const VALIDOS: [&str; 5] = ["REACHABLE", "STALE", "DELAY", "PROBE", "PERMANENT"];
    let mut tabla = HashMap::new();
    for linea in salida.lines() {
        let p: Vec<&str> = linea.split_whitespace().collect();
        if !p.iter().any(|x| VALIDOS.contains(x)) {
            continue;
        }
        if let [ip, "dev", interfaz, "lladdr", mac, ..] = p[..] {
            if ip.parse::<Ipv4Addr>().is_ok() && crate::escaner::mac_valida(&mac.to_lowercase()) {
                tabla.insert((interfaz.to_string(), ip.to_string()), mac.to_lowercase());
            }
        }
    }
    tabla
}

/// Tabla de vecinos como {(interfaz, ip): mac}.
pub async fn leer_arp() -> HashMap<(String, String), String> {
    match ejecutar("ip", &["neigh", "show"], 10).await {
        Ok(s) => interpretar_arp(&s),
        Err(e) => {
            registro::aviso(&format!("Error leyendo ARP: {e}"));
            HashMap::new()
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nmap_con_y_sin_mac() {
        let s = "Nmap scan report for 10.0.0.2\nHost is up.\nMAC Address: AA:BB:CC:00:11:22 (X)\n\
                 Nmap scan report for 10.0.0.1\nHost is up.\n";
        assert_eq!(
            interpretar_nmap(s),
            vec![("10.0.0.2".into(), Some("aa:bb:cc:00:11:22".into())), ("10.0.0.1".into(), None)]
        );
    }

    #[test]
    fn interfaces_filtradas_y_recortadas() {
        let j = r#"[{"ifname":"lo","addr_info":[{"family":"inet","local":"127.0.0.1","prefixlen":8}]},
          {"ifname":"eth0","addr_info":[{"family":"inet","local":"172.16.5.9","prefixlen":16},
                                        {"family":"inet","local":"192.168.0.50","prefixlen":32}]},
          {"ifname":"veth1","addr_info":[{"family":"inet","local":"10.0.0.1","prefixlen":24}]}]"#;
        let i = interpretar_interfaces(j);
        assert_eq!(i.len(), 1);
        assert_eq!(i[0].red, "172.16.4.0/22");
    }
}
