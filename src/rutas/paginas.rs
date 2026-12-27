//! Páginas HTML.
use crate::{sesion::Sesion, vistas, Estado};
use axum::{
    extract::{Extension, State},
    response::{IntoResponse, Redirect, Response},
};
use minijinja::{context, Value};

fn mostrar(app: &Estado, sesion: &Sesion, plantilla: &str, pagina: &str, datos: Value) -> Response {
    let Some(usuario) = sesion.usuario() else {
        return Redirect::to("/login").into_response();
    };
    // El nombre se envía ya puesto: si lo pintara el JavaScript, parpadearía.
    let visible = app.db.usuario(&usuario).ok().flatten().map(|u| u.nombre_display);
    let nombre_usuario = visible.filter(|n| !n.is_empty()).unwrap_or_else(|| usuario.clone());
    let contexto = context! {
        nombre_usuario => nombre_usuario,
        pagina => pagina,
        session_timeout => app.db.session_timeout(),
        usuario_actual => usuario,
        ..datos
    };
    vistas::pintar(app, sesion, plantilla, contexto)
}

pub async fn inicio(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    let datos = context! { dispositivos => app.escaner.leer() };
    mostrar(&app, &s, "index.html", "inicio", datos)
}

pub async fn confiables(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    let lista: Vec<Value> = app
        .db
        .confiables_con_nombre()
        .unwrap_or_default()
        .into_iter()
        .map(|(mac, nombre)| context! { mac, nombre })
        .collect();
    let datos = context! { lista_confiables => lista };
    mostrar(&app, &s, "paginas/confiables.html", "confiables", datos)
}

pub async fn historial(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    mostrar(&app, &s, "paginas/historial.html", "historial", context! {})
}

pub async fn perfil(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    mostrar(&app, &s, "paginas/perfil.html", "perfil", context! {})
}

pub async fn configuracion(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    mostrar(&app, &s, "paginas/configuracion.html", "configuracion", context! {})
}

pub async fn notificaciones(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    mostrar(&app, &s, "paginas/notificaciones.html", "notificaciones", context! {})
}
