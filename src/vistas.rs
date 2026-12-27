//! Plantillas: las mismas de la versión Flask, interpretadas con minijinja.
use crate::{registro, sesion::Sesion, Estado};
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use minijinja::{value::Kwargs, Environment, Error, ErrorKind, Value};
use std::{
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

/// Cambia en cada arranque: así, al actualizar, el navegador no sigue usando el JS o CSS anterior.
fn version() -> u64 {
    static VERSION: OnceLock<u64> = OnceLock::new();
    *VERSION.get_or_init(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// Equivalente de `url_for` para los pocos destinos que usan las plantillas.
fn url_for(destino: &str, args: Kwargs) -> Result<String, Error> {
    let url = match destino {
        "static" => format!("/static/{}?v={}", args.get::<&str>("filename")?, version()),
        "acceso.cambiar_credenciales" => "/cambiar-credenciales".into(),
        _ => return Err(Error::new(ErrorKind::InvalidOperation, format!("url_for desconocida: {destino}"))),
    };
    args.assert_all_used()?;
    Ok(url)
}

pub fn crear(carpeta: &str) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_loader(minijinja::path_loader(carpeta));
    env.add_function("url_for", url_for);
    env
}

pub fn pintar(app: &Estado, sesion: &Sesion, plantilla: &str, datos: Value) -> Response {
    let token = sesion.datos().csrf.clone();
    let token = Value::from(token);
    let contexto = minijinja::context! {
        csrf_token => Value::from_function(move || token.clone()),
        ..datos
    };
    match app.vistas.get_template(plantilla).and_then(|t| t.render(contexto)) {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            registro::error(&format!("Error en la plantilla {plantilla}: {e:#}"));
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
