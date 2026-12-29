//! Envío de mensajes por Telegram.
use crate::Estado;

/// Ok(true) si Telegram lo aceptó; Err con un motivo que no incluye el token.
pub async fn enviar(app: &Estado, token: &str, chat: &str, texto: &str) -> Result<bool, String> {
    let respuesta = app
        .http
        .post(format!("https://api.telegram.org/bot{token}/sendMessage"))
        .form(&[("chat_id", chat), ("text", texto)])
        .send()
        .await
        .map_err(|_| "error de conexión".to_string())?;
    let estado = respuesta.status();
    let cuerpo = respuesta.bytes().await.map_err(|_| "respuesta incompleta".to_string())?;
    let json: serde_json::Value =
        serde_json::from_slice(&cuerpo).map_err(|_| format!("HTTP {estado}"))?;
    Ok(json["ok"].as_bool().unwrap_or(false))
}

