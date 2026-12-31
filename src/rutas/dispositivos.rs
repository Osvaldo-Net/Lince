//! Escaneo, confianza, nombres y puertos.
use super::{autorizado, con_estado, limitar, ok, texto, Respuesta};
use crate::{escaner, escaner::mac_valida, red, registro, seguridad::Cliente, sesion::Sesion, Estado};
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

pub async fn cache(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
) -> Respuesta {
    limitar(&app, &c, "scan", &[(60, 60)])?;
    autorizado(&s)?;
    ok(json!(app.escaner.leer()))
}

pub async fn escanear(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
) -> Respuesta {
    limitar(&app, &c, "escanear", &[(6, 60)])?;
    autorizado(&s)?;
    if !escaner::actualizar(&app).await {
        return con_estado(StatusCode::BAD_GATEWAY, json!({ "error": "No se pudo escanear la red" }));
    }
    ok(json!(app.escaner.leer()))
}

/// La MAC del cuerpo, normalizada, si es válida.
fn mac_de(d: &Value) -> Option<String> {
    Some(texto(d, "mac").trim().to_lowercase()).filter(|m| mac_valida(m))
}

fn mac_no_valida() -> Respuesta {
    con_estado(StatusCode::BAD_REQUEST, json!({ "success": false, "message": "MAC no válida" }))
}

pub async fn agregar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let Some(mac) = mac_de(&d) else { return mac_no_valida() };
    app.db.agregar_confiable(&mac)?;
    // Solo se actualiza la caché; el siguiente ciclo refresca lo demás.
    app.escaner.modificar(&mac, |x| x.confiable = true);
    let fabricante = escaner::fabricante(&app, &mac).await;
    ok(json!({ "success": true, "nombre": app.db.nombre(&mac), "icono": app.db.icono(&mac), "fabricante": fabricante }))
}

pub async fn eliminar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let Some(mac) = mac_de(&d) else { return mac_no_valida() };
    app.db.eliminar_confiable(&mac)?;
    app.escaner.modificar(&mac, |x| x.confiable = false);
    ok(json!({ "success": true }))
}

pub async fn nombrar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let Some(mac) = mac_de(&d) else { return mac_no_valida() };
    let nombre: String = texto(&d, "nombre").trim().chars().take(64).collect();
    if nombre.is_empty() {
        return con_estado(StatusCode::BAD_REQUEST, json!({ "success": false, "message": "Nombre vacío" }));
    }
    app.db.guardar_nombre(&mac, &nombre)?;
    app.escaner.modificar(&mac, |x| x.nombre = Some(nombre.clone()));
    ok(json!({ "success": true, "mac": mac, "nombre": nombre }))
}

pub async fn iconar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let Some(mac) = mac_de(&d) else { return mac_no_valida() };
    let icono = texto(&d, "icono");
    if icono.len() > 32 || !icono.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        return con_estado(StatusCode::BAD_REQUEST, json!({ "success": false, "message": "Icono no válido" }));
    }
    app.db.guardar_icono(&mac, icono)?;
    app.escaner.modificar(&mac, |x| x.icono = Some(icono.to_string()).filter(|i| !i.is_empty()));
    ok(json!({ "success": true }))
}

pub async fn puertos(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
    Json(d): Json<Value>,
) -> Respuesta {
    limitar(&app, &c, "puertos", &[(6, 60)])?;
    autorizado(&s)?;
    let error = |m: &str| ok(json!({ "success": false, "message": m }));
    let ip = texto(&d, "ip").trim();
    if ip.is_empty() {
        return error("IP no proporcionada");
    }
    if ip.parse::<std::net::Ipv4Addr>().is_err() {
        return error("IP no válida");
    }
    match red::ejecutar("nmap", &["-T4", "-sT", "--top-ports", "100", "--open", "-n", ip], 20).await {
        Ok(salida) => {
            let puertos: Vec<Value> = salida
                .lines()
                .filter(|l| l.contains("/tcp") && l.contains("open"))
                .filter_map(|l| {
                    let mut p = l.split_whitespace();
                    let puerto = p.next()?;
                    Some(json!({ "puerto": puerto, "servicio": p.last().unwrap_or(puerto) }))
                })
                .collect();
            ok(json!({ "success": true, "puertos": puertos }))
        }
        Err(e) if e == "timeout" => error("El escaneo tardó demasiado"),
        Err(_) => {
            registro::aviso(&format!("Error en escaneo de puertos para IP {ip}"));
            error("Error al escanear puertos")
        }
    }
}
