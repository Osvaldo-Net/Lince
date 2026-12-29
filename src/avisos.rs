//! Alerta de dispositivo desconocido por todos los canales configurados.
use crate::{apprise, config, registro, telegram, Estado};

/// Devuelve false solo si conviene reintentar: había canales y fallaron todos.
/// Con que uno funcione no se reintenta, para no repetir el aviso en ese.
pub async fn alertar(app: &Estado, mac: &str, ip: &str, fab: &str) -> bool {
    let texto = config::alerta(&app.db.idioma_alertas(), ip, mac, fab);
    let (mut intentos, mut enviados) = (0, 0);

    let (token, chat) = app.db.telegram();
    if !token.is_empty() && !chat.is_empty() {
        intentos += 1;
        match telegram::enviar(app, &token, &chat, &texto).await {
            Ok(true) => enviados += 1,
            Ok(false) => registro::aviso("Alerta de Telegram rechazada"),
            Err(e) => registro::aviso(&format!("Alerta de Telegram no enviada ({e})")),
        }
    }

    let guardadas = app.db.apprise();
    if let Some(urls) = apprise::urls(&guardadas).filter(|u| !u.is_empty()) {
        intentos += 1;
        match apprise::enviar(&urls, &texto).await {
            Ok(()) => enviados += 1,
            Err(_) => registro::aviso("Alerta de Apprise no enviada (revisa las URL)"),
        }
    }

    intentos == 0 || enviados > 0
}
