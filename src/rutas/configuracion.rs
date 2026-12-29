//! Ajustes, idioma de alertas, interfaces y pruebas de notificación.
use super::{autorizado, con_estado, ok, texto, Respuesta};
use crate::{
    apprise,
    config::{idioma_valido, mensaje_prueba, CACHE_INTERVALO, SESION_DEFECTO},
    escaner, red,
    sesion::Sesion,
    telegram, Estado,
};
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

/// Entero que puede llegar como número o como texto.
fn entero(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str()?.trim().parse().ok())
}

/// Se llama al cambiar el idioma de la interfaz, para que las alertas lo sigan.
pub async fn idioma(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let idioma = d["idioma"].as_str().unwrap_or("es");
    if !idioma_valido(idioma) {
        return con_estado(StatusCode::BAD_REQUEST, json!({ "success": false, "message": "Idioma no soportado" }));
    }
    app.db.guardar_config("idioma_alertas", idioma)?;
    ok(json!({ "success": true, "idioma": idioma }))
}

pub async fn interfaces(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    ok(json!({
        "disponibles": red::listar_interfaces().await,
        "elegidas": app.db.interfaces_elegidas(),
    }))
}

pub async fn leer(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    let (token, chat) = app.db.telegram();
    let config = |clave: &str, defecto: u64| app.db.config(clave).unwrap_or_else(|| defecto.to_string());
    ok(json!({
        "telegram_token": token,
        "telegram_chat_id": chat,
        "apprise_urls": app.db.apprise(),
        "intervalo_monitoreo": config("intervalo_monitoreo", CACHE_INTERVALO),
        "session_timeout": config("session_timeout", SESION_DEFECTO),
        "idioma_alertas": app.db.idioma_alertas(),
    }))
}

pub async fn guardar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    autorizado(&s)?;
    let error = |m: &str| ok(json!({ "success": false, "message": m }));

    if let Some(pedidas) = d.get("interfaces") {
        let actuales = app.db.interfaces_elegidas();
        let disponibles = red::listar_interfaces().await;
        // Solo nombres que el sistema reporta: acaban como argumento de nmap.
        let valida = |n: &str| disponibles.iter().any(|i| i.nombre == n) || actuales.iter().any(|a| a == n);
        let nombres: Option<Vec<&str>> = pedidas
            .as_array()
            .and_then(|a| a.iter().map(|v| v.as_str().filter(|n| valida(n))).collect());
        let Some(nombres) = nombres else {
            return con_estado(StatusCode::BAD_REQUEST, json!({ "success": false, "message": "Interfaz no válida" }));
        };
        let mut unicas: Vec<&str> = Vec::new();
        for n in nombres {
            if !unicas.contains(&n) {
                unicas.push(n);
            }
        }
        let nuevas = unicas.join(",");
        if nuevas != actuales.join(",") {
            app.db.guardar_config("interfaces_escaneo", &nuevas)?;
            let tarea = app.clone();
            tokio::spawn(async move { escaner::actualizar(&tarea).await });
        }
    }
    if d.get("apprise_urls").is_some() {
        let Some(urls) = apprise::urls(texto(&d, "apprise_urls")) else {
            return error("URL de Apprise no válida");
        };
        app.db.guardar_config("apprise_urls", &urls.join("\n"))?;
    }
    for clave in ["telegram_token", "telegram_chat_id"] {
        if d.get(clave).is_some() {
            app.db.guardar_config(clave, texto(&d, clave).trim())?;
        }
    }
    if let Some(v) = d.get("intervalo_monitoreo") {
        let Some(n) = entero(v) else { return error("Intervalo inválido") };
        app.db.guardar_config("intervalo_monitoreo", &n.max(30).to_string())?;
    }
    if let Some(v) = d.get("session_timeout") {
        let Some(n) = entero(v) else { return error("Tiempo de sesión inválido") };
        app.db.guardar_config("session_timeout", &n.max(300).to_string())?;
    }
    if let Some(i) = d["idioma_alertas"].as_str().filter(|i| idioma_valido(i)) {
        app.db.guardar_config("idioma_alertas", i)?;
    }
    ok(json!({ "success": true }))
}

pub async fn probar_telegram(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    let (token, chat) = app.db.telegram();
    // Se devuelven claves, no textos: el navegador las traduce.
    if token.is_empty() || chat.is_empty() {
        return ok(json!({ "success": false, "message_key": "cfgTelegramNotSet" }));
    }
    match telegram::enviar(&app, &token, &chat, mensaje_prueba(&app.db.idioma_alertas())).await {
        Ok(enviado) => ok(json!({
            "success": enviado,
            "message_key": if enviado { "cfgTelegramTestOk" } else { "cfgTelegramTestFail" },
        })),
        Err(_) => ok(json!({ "success": false, "message_key": "cfgTelegramConnError" })),
    }
}

pub async fn probar_apprise(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    let resultado = |exito: bool, clave: &str| ok(json!({ "success": exito, "message_key": clave }));
    let guardadas = app.db.apprise();
    let Some(urls) = apprise::urls(&guardadas).filter(|u| !u.is_empty()) else {
        return resultado(false, "appriseNotSet");
    };
    match apprise::enviar(&urls, mensaje_prueba(&app.db.idioma_alertas())).await {
        Ok(()) => resultado(true, "appriseOk"),
        Err(apprise::Fallo::NoInstalado) => resultado(false, "appriseMissing"),
        Err(_) => resultado(false, "appriseFail"),
    }
}
