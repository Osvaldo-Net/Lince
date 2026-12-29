//! Rutas de la aplicación.
mod acceso;
mod configuracion;
mod dispositivos;
mod historial;
mod paginas;
mod perfil;
pub mod sso;

use crate::{limite::Regla, registro, seguridad, seguridad::Cliente, sesion, sesion::Sesion, Estado};
use axum::{
    http::StatusCode,
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};

/// Respuesta de error ya construida, para poder usar `?` en las rutas.
pub struct Fallo(Response);
pub type Respuesta = Result<Response, Fallo>;

impl IntoResponse for Fallo {
    fn into_response(self) -> Response {
        self.0
    }
}

impl From<rusqlite::Error> for Fallo {
    fn from(e: rusqlite::Error) -> Self {
        registro::error(&format!("Error de base de datos: {e}"));
        Fallo(StatusCode::INTERNAL_SERVER_ERROR.into_response())
    }
}

/// El usuario de la sesión o un 401.
pub fn autorizado(sesion: &Sesion) -> Result<String, Fallo> {
    sesion.usuario().ok_or_else(|| {
        Fallo((StatusCode::UNAUTHORIZED, Json(json!({ "error": "No autorizado" }))).into_response())
    })
}

pub fn limitar(app: &Estado, cliente: &Cliente, ruta: &'static str, reglas: &[Regla]) -> Result<(), Fallo> {
    if app.limites.permitir(ruta, cliente.ip, reglas) {
        return Ok(());
    }
    Err(Fallo(
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "success": false,
                "message": "Demasiadas solicitudes. Esperá un momento e intentá de nuevo."
            })),
        )
            .into_response(),
    ))
}

pub fn ok(valor: Value) -> Respuesta {
    Ok(Json(valor).into_response())
}

pub fn con_estado(estado: StatusCode, valor: Value) -> Respuesta {
    Ok((estado, Json(valor)).into_response())
}

/// Campo de texto de un cuerpo JSON ("" si falta).
pub fn texto<'a>(datos: &'a Value, clave: &str) -> &'a str {
    datos[clave].as_str().unwrap_or_default()
}

pub fn crear(estado: Estado) -> Router {
    Router::new()
        .route("/", get(paginas::inicio))
        .route("/confiables", get(paginas::confiables))
        .route("/historial", get(paginas::historial))
        .route("/perfil", get(paginas::perfil))
        .route("/configuracion", get(paginas::configuracion))
        .route("/notificaciones", get(paginas::notificaciones))
        .route("/login", get(acceso::login).post(acceso::entrar))
        .route("/logout", get(acceso::salir))
        .route("/login/sso", get(sso::iniciar))
        .route("/login/sso/callback", get(sso::retorno))
        .route("/cambiar-credenciales", get(acceso::cambio).post(acceso::guardar_cambio))
        .route("/api/cambiar-credenciales", post(acceso::api_cambiar))
        .route("/api/sesion", get(acceso::api_sesion))
        .route("/api/scan", get(dispositivos::cache).post(dispositivos::escanear))
        .route("/api/agregar", post(dispositivos::agregar))
        .route("/api/eliminar", post(dispositivos::eliminar))
        .route("/api/nombrar", post(dispositivos::nombrar))
        .route("/api/icono", post(dispositivos::iconar))
        .route("/api/puertos", post(dispositivos::puertos))
        .route("/api/historial", get(historial::listar))
        .route("/api/historial/limpiar", post(historial::limpiar))
        .route("/api/perfil", get(perfil::leer).post(perfil::guardar))
        .route("/api/idioma", post(configuracion::idioma))
        .route("/api/interfaces", get(configuracion::interfaces))
        .route("/api/configuracion", get(configuracion::leer).post(configuracion::guardar))
        .route("/api/telegram/test", post(configuracion::probar_telegram))
        .route("/api/apprise/test", post(configuracion::probar_apprise))
        .nest_service("/static", tower_http::services::ServeDir::new("static"))
        // La última capa añadida es la primera en ejecutarse.
        .layer(middleware::from_fn_with_state(estado.clone(), sesion::capa))
        .layer(middleware::from_fn_with_state(estado.clone(), seguridad::capa))
        .with_state(estado)
}
