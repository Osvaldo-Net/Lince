//! Alerta de dispositivo desconocido por las URL de Apprise configuradas.
use crate::{apprise, config, registro, Estado};

/// Devuelve false solo si el envío falló y conviene reintentar.
pub async fn alertar(app: &Estado, mac: &str, ip: &str, fab: &str) -> bool {
    let guardadas = app.db.apprise();
    let Some(urls) = apprise::urls(&guardadas).filter(|u| !u.is_empty()) else {
        return true;
    };
    let texto = config::alerta(&app.db.idioma_alertas(), ip, mac, fab);
    let enviado = apprise::enviar(&urls, &texto).await.is_ok();
    if !enviado {
        registro::aviso("Alerta no enviada (revisa las URL de Apprise), se reintentará");
    }
    enviado
}
