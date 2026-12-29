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

/// JSON para incrustar en la página; "<" escapado para que un nombre no cierre el <script>.
fn incrustar(datos: &impl serde::Serialize) -> String {
    serde_json::to_string(datos).unwrap_or_else(|_| "[]".into()).replace('<', "\\u003c")
}

pub async fn inicio(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    let datos = context! { datos => incrustar(&app.escaner.leer()) };
    mostrar(&app, &s, "index.html", "inicio", datos)
}

pub async fn confiables(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Response {
    let vistos = app.escaner.leer();
    let lista: Vec<serde_json::Value> = app
        .db
        .confiables_con_nombre()
        .unwrap_or_default()
        .into_iter()
        .map(|(mac, nombre)| {
            let fabricante = vistos.iter().find(|d| d.mac == mac).map(|d| d.fabricante.clone());
            let icono = app.db.icono(&mac);
            serde_json::json!({ "mac": mac, "nombre": nombre, "icono": icono, "fabricante": fabricante })
        })
        .collect();
    let datos = context! { datos => incrustar(&lista) };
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
