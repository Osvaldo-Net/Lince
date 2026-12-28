//! Sesión en una cookie cifrada y comprobaciones previas a cada petición.
use crate::{seguridad::Cliente, Estado};
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    Json,
};
use axum_extra::extract::cookie::{Cookie, Key, PrivateCookieJar, SameSite};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha512};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

const COOKIE: &str = "lince_sesion";

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Datos {
    pub usuario: Option<String>,
    #[serde(default)]
    pub ultimo_acceso: f64,
    #[serde(default)]
    pub auth_method: String,
    #[serde(default)]
    pub csrf: String,
    /// Datos temporales del flujo OIDC: (state, nonce, verificador PKCE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oidc: Option<(String, String, String)>,
}

/// Sesión de la petición en curso; los cambios se guardan al responder.
#[derive(Clone, Default)]
pub struct Sesion(Arc<Mutex<Datos>>);

impl Sesion {
    pub fn datos(&self) -> MutexGuard<'_, Datos> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn usuario(&self) -> Option<String> {
        self.datos().usuario.clone()
    }

    pub fn es_sso(&self) -> bool {
        self.datos().auth_method == "sso"
    }

    /// Inicia sesión con un token CSRF nuevo.
    pub fn iniciar(&self, usuario: String, metodo: &str) {
        *self.datos() = Datos {
            usuario: Some(usuario),
            ultimo_acceso: ahora(),
            auth_method: metodo.into(),
            csrf: token_aleatorio(),
            oidc: None,
        };
    }

    pub fn cerrar(&self) {
        *self.datos() = Datos::default();
    }
}

pub fn ahora() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub fn token_aleatorio() -> String {
    rand::rng().random::<[u8; 32]>().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn derivar_clave(secreto: &str) -> Key {
    Key::from(&Sha512::digest(secreto.as_bytes()))
}

/// True si la sesión local todavía usa la contraseña temporal.
pub fn cambio_pendiente(app: &Estado, sesion: &Sesion) -> bool {
    if sesion.es_sso() {
        return false;
    }
    let Some(usuario) = sesion.usuario() else { return false };
    matches!(app.db.usuario(&usuario), Ok(Some(u)) if u.debe_cambiar)
}

fn error_json(estado: StatusCode, texto: &str) -> Response {
    (estado, Json(json!({ "error": texto }))).into_response()
}

/// Valida el token CSRF de un POST (cabecera o campo de formulario).
async fn csrf_valido(req: Request, esperado: &str) -> (bool, Request) {
    if esperado.is_empty() {
        return (false, req);
    }
    if let Some(v) = req.headers().get("x-csrftoken") {
        let ok = v.as_bytes() == esperado.as_bytes();
        return (ok, req);
    }
    let (partes, cuerpo) = req.into_parts();
    let bytes = to_bytes(cuerpo, 64 * 1024).await.unwrap_or_default();
    let ok = serde_urlencoded::from_bytes::<Vec<(String, String)>>(&bytes)
        .map(|f| f.iter().any(|(k, v)| k == "csrf_token" && v == esperado))
        .unwrap_or(false);
    (ok, Request::from_parts(partes, Body::from(bytes)))
}

/// CSRF, expiración de sesión y cambio obligatorio de credenciales.
async fn comprobar(app: &Estado, sesion: &Sesion, req: Request) -> Result<Request, Response> {
    let ruta = req.uri().path().to_string();
    let estatica = ruta.starts_with("/static");

    let mut req = req;
    if req.method() == Method::POST && ruta != "/login" && !ruta.starts_with("/login/") {
        let esperado = sesion.datos().csrf.clone();
        let (ok, devuelta) = csrf_valido(req, &esperado).await;
        if !ok {
            return Err((StatusCode::BAD_REQUEST, "Token CSRF no válido o ausente").into_response());
        }
        req = devuelta;
    }

    if !(estatica || ruta.starts_with("/login")) && sesion.usuario().is_some() {
        let timeout = app.db.session_timeout() as f64;
        let ahora = ahora();
        if ahora - sesion.datos().ultimo_acceso > timeout {
            sesion.cerrar();
            return Err(if ruta.starts_with("/api/") {
                error_json(StatusCode::UNAUTHORIZED, "Sesión expirada")
            } else {
                Redirect::to("/login?timeout=1").into_response()
            });
        }
        // Las consultas automáticas de la página no cuentan como actividad.
        if !req.headers().contains_key("x-lince-auto") {
            sesion.datos().ultimo_acceso = ahora;
        }
    }

    // /api/idioma se permite porque la pantalla de cambio tiene selector de idioma.
    let permitida = matches!(ruta.as_str(), "/cambiar-credenciales" | "/logout" | "/login" | "/api/idioma")
        || estatica
        || ruta.starts_with("/login/");
    if !permitida && cambio_pendiente(app, sesion) {
        return Err(if ruta.starts_with("/api/") {
            error_json(StatusCode::FORBIDDEN, "Debes cambiar tus credenciales")
        } else {
            Redirect::to("/cambiar-credenciales").into_response()
        });
    }
    Ok(req)
}

pub async fn capa(State(app): State<Estado>, mut req: Request, next: Next) -> Response {
    let jar = PrivateCookieJar::from_headers(req.headers(), app.clave_cookies.clone());
    let previa = jar.get(COOKIE);
    let datos: Datos = previa
        .as_ref()
        .and_then(|c| serde_json::from_str(c.value()).ok())
        .unwrap_or_default();
    let sesion = Sesion(Arc::new(Mutex::new(datos)));
    req.extensions_mut().insert(sesion.clone());
    let seguro = req.extensions().get::<Cliente>().is_some_and(|c| c.cookie_segura);
    let estatica = req.uri().path().starts_with("/static");
    let cache = if req.uri().query().is_some_and(|q| q.starts_with("v="))
        || req.uri().path().starts_with("/static/fonts/")
    {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };

    let mut respuesta = match comprobar(&app, &sesion, req).await {
        Ok(req) => next.run(req).await,
        Err(r) => r,
    };
    if estatica {
        // Con `?v=` la URL cambia al actualizar; sin ella hay que revalidar siempre.
        respuesta.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        return respuesta;
    }

    let d = sesion.datos().clone();
    let vacia = d.usuario.is_none() && d.oidc.is_none();
    if vacia && previa.is_none() {
        return respuesta;
    }
    let base = Cookie::build((COOKIE, serde_json::to_string(&d).unwrap_or_default()))
        .path("/")
        .http_only(true)
        .secure(seguro)
        .same_site(SameSite::Lax)
        .build();
    let jar = if vacia {
        jar.remove(base)
    } else {
        let mut c = base;
        c.set_max_age(time::Duration::seconds(
            app.db.session_timeout() as i64,
        ));
        jar.add(c)
    };
    for v in jar.into_response().headers().get_all(header::SET_COOKIE) {
        respuesta.headers_mut().append(header::SET_COOKIE, v.clone());
    }
    respuesta
}
