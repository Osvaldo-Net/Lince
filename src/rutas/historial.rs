//! Consulta y borrado del historial.
use super::{autorizado, ok, Respuesta};
use crate::{sesion::Sesion, Estado};
use axum::extract::{Extension, Query, State};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::HashMap;

pub async fn listar(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Query(q): Query<HashMap<String, String>>,
) -> Respuesta {
    autorizado(&s)?;
    let campo = |k: &str| q.get(k).map(|v| v.to_lowercase()).unwrap_or_default();
    let mac = campo("mac");
    let evento = Some(campo("evento"))
        .filter(|e| e == "conectado" || e == "desconectado")
        .unwrap_or_default();
    let limite: i64 = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100).min(500);

    let c = app.db.conectar()?;
    let mut consulta = c.prepare(
        "SELECT mac,ip,fabricante,confiable,nombre,evento,\
         datetime(visto_en,'unixepoch','localtime') FROM historial_dispositivos \
         WHERE (?1='' OR mac=?1) AND (?2='' OR evento=?2) ORDER BY visto_en DESC LIMIT ?3",
    )?;
    let filas = consulta
        .query_map(params![mac, evento, limite], |r| {
            Ok(json!({
                "mac": r.get::<_, String>(0)?,
                "ip": r.get::<_, String>(1)?,
                "fabricante": r.get::<_, Option<String>>(2)?,
                "confiable": r.get::<_, i64>(3)?,
                "nombre": r.get::<_, Option<String>>(4)?,
                "evento": r.get::<_, String>(5)?,
                "fecha": r.get::<_, Option<String>>(6)?,
            }))
        })?
        .collect::<rusqlite::Result<Vec<Value>>>()?;
    ok(Value::Array(filas))
}

pub async fn limpiar(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    app.db.conectar()?.execute("DELETE FROM historial_dispositivos", [])?;
    ok(json!({ "success": true }))
}
