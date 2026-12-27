//! Proxy de confianza, cabeceras de seguridad y reglas de credenciales.
use crate::{config::en_red, Estado};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue},
    middleware::Next,
    response::Response,
};
use std::net::{IpAddr, SocketAddr};

/// Datos del cliente, teniendo en cuenta el proxy inverso si es de confianza.
#[derive(Clone)]
pub struct Cliente {
    pub ip: IpAddr,
    pub https: bool,
    pub host: String,
    /// La cookie se marca Secure solo si se llega por https: en http directo
    /// el navegador la descartaría y no se podría entrar.
    pub cookie_segura: bool,
}

fn ultimo(h: &HeaderMap, nombre: &str) -> Option<String> {
    let v = h.get_all(nombre).iter().next_back()?.to_str().ok()?;
    v.rsplit(',').next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub async fn capa(
    State(app): State<Estado>,
    ConnectInfo(origen): ConnectInfo<SocketAddr>,
    mut req: Request,
    next: Next,
) -> Response {
    let mut cliente = Cliente {
        ip: origen.ip().to_canonical(),
        https: false,
        // Falsear esta cabecera solo afecta a la cookie de quien la envía.
        cookie_segura: ultimo(req.headers(), "x-forwarded-proto").as_deref() == Some("https"),
        host: req.headers().get("host").and_then(|h| h.to_str().ok()).unwrap_or_default().to_string(),
    };
    // X-Forwarded-* solo si conecta un proxy de confianza: si no, cualquiera
    // podría falsear su IP y saltarse el límite de intentos de login.
    if app.config.proxies.iter().any(|&red| en_red(cliente.ip, red)) {
        let h = req.headers();
        if let Some(ip) = ultimo(h, "x-forwarded-for").and_then(|v| v.parse().ok()) {
            cliente.ip = ip;
        }
        if let Some(p) = ultimo(h, "x-forwarded-proto") {
            cliente.https = p.eq_ignore_ascii_case("https");
        }
        if let Some(host) = ultimo(h, "x-forwarded-host") {
            cliente.host = host;
        }
    }
    let https = cliente.https;
    req.extensions_mut().insert(cliente);

    let mut respuesta = next.run(req).await;
    let h = respuesta.headers_mut();

    let mut form_action = "'self'".to_string();
    if let Some(o) = &app.config.oidc {
        // El navegador salta al proveedor de identidad durante el flujo OIDC.
        if let Ok(u) = openidconnect::url::Url::parse(&o.issuer) {
            form_action = format!("'self' {}", u.origin().ascii_serialization());
        }
    }
    let csp = format!(
        "default-src 'self'; \
         script-src 'self' 'unsafe-inline' https://cdn.tailwindcss.com https://unpkg.com; \
         style-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net https://fonts.googleapis.com; \
         font-src 'self' https://fonts.gstatic.com https://cdn.jsdelivr.net; \
         img-src 'self' data: https://cdn.jsdelivr.net; \
         connect-src 'self' https://unpkg.com; \
         form-action {form_action}"
    );
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.insert("content-security-policy", v);
    }
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    if https {
        h.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31556926; includeSubDomains"),
        );
    }
    respuesta
}

pub fn contrasena_segura(c: &str) -> bool {
    const ESPECIALES: &str = "!@#$%^&*(),.?\":{}|<>_-+=/\\[]~";
    c.chars().count() >= 8
        && c.chars().any(|x| x.is_ascii_uppercase())
        && c.chars().any(|x| x.is_ascii_lowercase())
        && c.chars().any(|x| x.is_ascii_digit())
        && c.chars().any(|x| ESPECIALES.contains(x))
}

/// Misma regla que `^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$`.
pub fn correo_valido(c: &str) -> bool {
    let Some((local, dominio)) = c.split_once('@') else { return false };
    let Some((nombre, tld)) = dominio.rsplit_once('.') else { return false };
    !local.is_empty()
        && local.chars().all(|x| x.is_ascii_alphanumeric() || "._%+-".contains(x))
        && !nombre.is_empty()
        && nombre.chars().all(|x| x.is_ascii_alphanumeric() || ".-".contains(x))
        && tld.len() >= 2
        && tld.chars().all(|x| x.is_ascii_alphabetic())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn correos() {
        assert!(correo_valido("a.b+c@casa.local.es"));
        for malo in ["", "a@b", "a b@c.es", "@c.es", "a@.es", "a@c.e1", "a@b@c.es"] {
            assert!(!correo_valido(malo), "{malo}");
        }
    }

    #[test]
    fn contrasenas() {
        assert!(contrasena_segura("Abcdef1!"));
        for mala in ["Abc1!", "abcdef1!", "ABCDEF1!", "Abcdefg!", "Abcdefg1"] {
            assert!(!contrasena_segura(mala), "{mala}");
        }
    }
}
