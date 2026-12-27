//! Perfil del usuario.
use super::{autorizado, con_estado, ok, texto, Respuesta};
use crate::{sesion::Sesion, Estado};
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use serde_json::{json, Value};

pub async fn leer(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    let usuario = autorizado(&s)?;
    let nombre = app.db.usuario(&usuario)?.map(|u| u.nombre_display).unwrap_or_default();
    ok(json!({
        "usuario": usuario,
        "auth_provider": if s.es_sso() { "sso" } else { "local" },
        "nombre_display": nombre,
    }))
}

pub async fn guardar(State(app): State<Estado>, Extension(s): Extension<Sesion>, Json(d): Json<Value>) -> Respuesta {
    let usuario = autorizado(&s)?;
    // Con SSO el nombre lo gestiona el proveedor de identidad.
    if s.es_sso() {
        return con_estado(
            StatusCode::FORBIDDEN,
            json!({ "success": false, "message_key": "profileSsoCredError" }),
        );
    }
    let nombre: String = texto(&d, "nombre_display").trim().chars().take(64).collect();
    app.db.guardar_nombre_display(&usuario, &nombre)?;
    ok(json!({ "success": true, "nombre_display": nombre }))
}
