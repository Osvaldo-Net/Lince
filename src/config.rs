//! Configuración leída de las variables de entorno y constantes.
use std::{collections::HashSet, env, net::IpAddr};

pub const CACHE_INTERVALO: u64 = 120;
pub const HISTORIAL_DIAS: u64 = 30;
pub const SESION_DEFECTO: u64 = 8 * 3600;

pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// Vacío = sin filtro.
    pub correos: HashSet<String>,
    pub auto_crear: bool,
}

pub struct Config {
    pub secret_key: String,
    pub oidc: Option<OidcConfig>,
    pub public_url: String,
    pub sin_login_local: bool,
    pub proxies: Vec<(IpAddr, u8)>,
    aviso_login_local: bool,
}

fn var(nombre: &str) -> String {
    env::var(nombre).unwrap_or_default()
}

/// "10.0.0.0/8" o una IP suelta.
fn red_cidr(texto: &str) -> Option<(IpAddr, u8)> {
    let (ip, prefijo) = match texto.split_once('/') {
        Some((ip, p)) => (ip, Some(p.parse::<u8>().ok()?)),
        None => (texto, None),
    };
    let ip: IpAddr = ip.parse().ok()?;
    let max = if ip.is_ipv4() { 32 } else { 128 };
    let prefijo = prefijo.unwrap_or(max);
    (prefijo <= max).then_some((ip, prefijo))
}

pub fn en_red(ip: IpAddr, (red, prefijo): (IpAddr, u8)) -> bool {
    match (ip.to_canonical(), red) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let m = u32::MAX.checked_shl(32 - u32::from(prefijo)).unwrap_or(0);
            u32::from(a) & m == u32::from(b) & m
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let m = u128::MAX.checked_shl(128 - u32::from(prefijo)).unwrap_or(0);
            u128::from(a) & m == u128::from(b) & m
        }
        _ => false,
    }
}

impl Config {
    pub fn del_entorno() -> Result<Self, String> {
        let secret_key = var("SECRET_KEY");
        if secret_key.is_empty() {
            return Err("SECRET_KEY no definida en variables de entorno. \
                        Genera una con: openssl rand -hex 32"
                .into());
        }

        // Admite el issuer con o sin el sufijo del discovery endpoint.
        let issuer = var("OIDC_ISSUER");
        let issuer = issuer.trim_end_matches('/');
        let issuer = issuer.strip_suffix("/.well-known/openid-configuration").unwrap_or(issuer);
        let (client_id, client_secret) = (var("OIDC_CLIENT_ID"), var("OIDC_CLIENT_SECRET"));

        let oidc = (!issuer.is_empty() && !client_id.is_empty() && !client_secret.is_empty()).then(|| {
            let correos: HashSet<String> = var("OIDC_ALLOWED_EMAILS")
                .split(',')
                .map(|c| c.trim().to_lowercase())
                .filter(|c| !c.is_empty())
                .collect();
            // Sin definir: solo se crean cuentas si hay una lista que limite quién entra.
            let auto = var("OIDC_AUTO_CREATE");
            let auto_crear = if auto.is_empty() {
                !correos.is_empty()
            } else {
                auto.trim().eq_ignore_ascii_case("true")
            };
            OidcConfig { issuer: issuer.to_string(), client_id, client_secret, correos, auto_crear }
        });

        let proxies = var("TRUSTED_PROXIES");
        let proxies = if proxies.is_empty() { "127.0.0.1,::1".to_string() } else { proxies };
        let proxies = proxies
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| red_cidr(p).ok_or_else(|| format!("TRUSTED_PROXIES no válido: {p}")))
            .collect::<Result<Vec<_>, _>>()?;

        // Sin SSO activo se ignora, para no quedarse sin forma de entrar.
        let pedido = var("DISABLE_LOCAL_LOGIN").eq_ignore_ascii_case("true");

        Ok(Self {
            secret_key,
            sin_login_local: pedido && oidc.is_some(),
            aviso_login_local: pedido && oidc.is_none(),
            oidc,
            public_url: var("PUBLIC_URL").trim_end_matches('/').to_string(),
            proxies,
        })
    }

    /// Avisos de arranque (se llama cuando el log ya está disponible).
    pub fn avisar(&self) {
        if self.aviso_login_local {
            crate::registro::aviso(
                "DISABLE_LOCAL_LOGIN=true pero OIDC no está activo (faltan variables OIDC_*). \
                 Se ignora y se mantiene el login local para evitar quedarte sin acceso.",
            );
        }
        if let Some(o) = &self.oidc {
            crate::registro::info(&format!("SSO/OIDC habilitado. Issuer: {}", o.issuer));
            if o.auto_crear && o.correos.is_empty() {
                crate::registro::aviso(
                    "OIDC_AUTO_CREATE=true sin OIDC_ALLOWED_EMAILS: cualquier usuario de tu \
                     proveedor de identidad puede entrar como admin.",
                );
            }
        }
    }
}

/// Texto de la alerta de dispositivo nuevo en el idioma elegido.
pub fn alerta(idioma: &str, ip: &str, mac: &str, fab: &str) -> String {
    match idioma {
        "en" => format!("⚠️ NEW DEVICE\nIP: {ip}\nMAC: {mac}\nVENDOR: {fab}"),
        "fr" => format!("⚠️ NOUVEL APPAREIL\nIP: {ip}\nMAC: {mac}\nFABRICANT: {fab}"),
        _ => format!("⚠️ NUEVO DISPOSITIVO\nIP: {ip}\nMAC: {mac}\nFAB: {fab}"),
    }
}

pub fn mensaje_prueba(idioma: &str) -> &'static str {
    match idioma {
        "en" => "✅ Lince: test connection successful",
        "fr" => "✅ Lince : connexion de test réussie",
        _ => "✅ Lince: conexión de prueba exitosa",
    }
}

pub fn idioma_valido(idioma: &str) -> bool {
    matches!(idioma, "es" | "en" | "fr")
}
