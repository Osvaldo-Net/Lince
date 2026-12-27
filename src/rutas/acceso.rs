//! Login, logout, estado de sesión y cambio de credenciales.
use super::{autorizado, con_estado, limitar, ok, texto, Fallo, Respuesta};
use crate::{
    registro,
    seguridad::{contrasena_segura, correo_valido, Cliente},
    sesion::{ahora, cambio_pendiente, Sesion},
    vistas, Estado,
};
use axum::{
    extract::{rejection::FormRejection, Extension, Form, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
    Json,
};
use minijinja::context;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

const LIMITE_LOGIN: [(u32, u64); 2] = [(10, 60), (30, 3600)];

fn pantalla_login(app: &Estado, sesion: &Sesion, error: bool, timeout: bool, sso_error: bool) -> Respuesta {
    let datos = context! {
        error,
        timeout,
        sso_error,
        oidc_enabled => app.config.oidc.is_some(),
        disable_local_login => app.config.sin_login_local,
    };
    Ok(vistas::pintar(app, sesion, "login.html", datos))
}

/// bcrypt tarda a propósito: se calcula fuera de los hilos que atienden peticiones.
pub async fn verificar(app: &Estado, usuario: &str, contrasena: String) -> Result<bool, Fallo> {
    let Some(u) = app.db.usuario(usuario)? else { return Ok(false) };
    Ok(tokio::task::spawn_blocking(move || bcrypt::verify(contrasena, &u.contrasena).unwrap_or(false))
        .await
        .unwrap_or(false))
}

pub async fn hashear(contrasena: String) -> Result<String, Fallo> {
    tokio::task::spawn_blocking(move || bcrypt::hash(contrasena, 12))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| Fallo(StatusCode::INTERNAL_SERVER_ERROR.into_response()))
}

pub async fn login(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
    Query(q): Query<HashMap<String, String>>,
) -> Respuesta {
    limitar(&app, &c, "login", &LIMITE_LOGIN)?;
    let presente = |k: &str| q.get(k).is_some_and(|v| !v.is_empty());
    pantalla_login(&app, &s, false, presente("timeout"), presente("error"))
}

#[derive(Deserialize)]
pub struct Credenciales {
    usuario: String,
    contrasena: String,
}

pub async fn entrar(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
    formulario: Result<Form<Credenciales>, FormRejection>,
) -> Respuesta {
    limitar(&app, &c, "login", &LIMITE_LOGIN)?;
    // También se bloquea el POST directo, no solo el formulario.
    if app.config.sin_login_local {
        registro::info("Intento de login local bloqueado (DISABLE_LOCAL_LOGIN=true)");
        return Ok(Redirect::to("/login").into_response());
    }
    let Ok(Form(f)) = formulario else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    if verificar(&app, &f.usuario, f.contrasena).await? {
        s.iniciar(f.usuario.clone(), "local");
        registro::info(&format!("Login exitoso: {}", f.usuario));
        let destino = if cambio_pendiente(&app, &s) { "/cambiar-credenciales" } else { "/" };
        return Ok(Redirect::to(destino).into_response());
    }
    registro::info(&format!("Login fallido para: {}", f.usuario));
    pantalla_login(&app, &s, true, false, false)
}

pub async fn salir(Extension(s): Extension<Sesion>) -> Redirect {
    let usuario = s.usuario().unwrap_or_else(|| "None".into());
    s.cerrar();
    registro::info(&format!("Usuario {usuario} cerro sesion"));
    Redirect::to("/login")
}

/// Segundos que quedan de sesión. Con X-Lince-Auto no la renueva.
pub async fn api_sesion(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    let total = app.db.session_timeout();
    let restante = total as f64 - (ahora() - s.datos().ultimo_acceso);
    ok(json!({ "restante": restante.max(0.0) as u64, "total": total }))
}

fn pantalla_cambio(app: &Estado, sesion: &Sesion, error: Option<&str>) -> Respuesta {
    Ok(vistas::pintar(app, sesion, "cambiar_credenciales.html", context! { error }))
}

/// Esta pantalla no pide la contraseña actual, así que solo sirve para el
/// cambio obligatorio inicial. Lo demás va por /api/cambiar-credenciales.
pub async fn cambio(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    if s.usuario().is_none() {
        return Ok(Redirect::to("/login").into_response());
    }
    if !cambio_pendiente(&app, &s) {
        return Ok(Redirect::to("/").into_response());
    }
    pantalla_cambio(&app, &s, None)
}

#[derive(Deserialize)]
pub struct CambioInicial {
    nuevo_usuario: String,
    nueva_contrasena: String,
    confirmar_contrasena: String,
}

pub async fn guardar_cambio(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    formulario: Result<Form<CambioInicial>, FormRejection>,
) -> Respuesta {
    let Some(actual) = s.usuario() else {
        return Ok(Redirect::to("/login").into_response());
    };
    if !cambio_pendiente(&app, &s) {
        return Ok(Redirect::to("/").into_response());
    }
    let Ok(Form(f)) = formulario else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let nuevo = f.nuevo_usuario.trim().to_lowercase();
    if !correo_valido(&nuevo) {
        return pantalla_cambio(&app, &s, Some("El usuario debe ser un correo válido"));
    }
    if f.nueva_contrasena != f.confirmar_contrasena {
        return pantalla_cambio(&app, &s, Some("Las contraseñas no coinciden"));
    }
    if !contrasena_segura(&f.nueva_contrasena) {
        return pantalla_cambio(&app, &s, Some("La contraseña no cumple los requisitos"));
    }
    let hash = hashear(f.nueva_contrasena).await?;
    app.db.cambiar_credenciales(&actual, &nuevo, Some(&hash))?;
    s.datos().usuario = Some(nuevo);
    Ok(Redirect::to("/").into_response())
}

pub async fn api_cambiar(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Json(d): Json<Value>,
) -> Respuesta {
    let actual = autorizado(&s)?;
    // Depende de cómo se inició ESTA sesión, no de cómo se creó la cuenta.
    if s.es_sso() {
        return con_estado(
            StatusCode::FORBIDDEN,
            json!({ "success": false, "message_key": "profileSsoCredError" }),
        );
    }
    let nuevo = texto(&d, "nuevo_usuario").trim().to_lowercase();
    let nueva = texto(&d, "nueva_contrasena").to_string();
    let error = |m: &str| ok(json!({ "success": false, "message": m }));

    if !verificar(&app, &actual, texto(&d, "contrasena_actual").to_string()).await? {
        return error("La contraseña actual es incorrecta");
    }
    if !nuevo.is_empty() && !correo_valido(&nuevo) {
        return error("El correo no tiene un formato válido");
    }
    if !nueva.is_empty() {
        if nueva != texto(&d, "confirmar_contrasena") {
            return error("Las contraseñas nuevas no coinciden");
        }
        if !contrasena_segura(&nueva) {
            return error("La contraseña no cumple los requisitos de seguridad");
        }
    }
    let usuario = if nuevo.is_empty() { actual.clone() } else { nuevo };
    let hash = if nueva.is_empty() { None } else { Some(hashear(nueva).await?) };
    app.db.cambiar_credenciales(&actual, &usuario, hash.as_deref())?;
    s.datos().usuario = Some(usuario.clone());
    ok(json!({ "success": true, "usuario": usuario }))
}
