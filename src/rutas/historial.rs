//! Consulta y borrado del historial.
use super::{autorizado, ok, Respuesta};
use crate::{sesion::Sesion, Estado};
use axum::extract::{Extension, Query, State};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

pub async fn listar(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Query(q): Query<HashMap<String, String>>,
) -> Respuesta {
    autorizado(&s)?;
    let campo = |k: &str| q.get(k).map(|v| v.trim().to_lowercase()).unwrap_or_default();
    let evento = Some(campo("evento"))
        .filter(|e| e == "conectado" || e == "desconectado")
        .unwrap_or_default();
    let limite: usize = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100).min(500);
    ok(Value::Array(consultar(&app.db.conectar()?, &campo("q"), &evento, limite)?))
}

/// Últimos eventos. `texto` (en minúsculas) se busca en la MAC, la IP y el nombre,
/// tanto el que tenía el equipo entonces como el actual.
fn consultar(c: &Connection, texto: &str, evento: &str, limite: usize) -> rusqlite::Result<Vec<Value>> {
    let mut consulta = c.prepare(
        "SELECT h.mac,h.ip,h.fabricante,h.confiable,COALESCE(n.nombre,h.nombre),h.evento,\
         datetime(h.visto_en,'unixepoch','localtime'),h.nombre FROM historial_dispositivos h \
         LEFT JOIN nombres_dispositivos n ON n.mac=h.mac \
         WHERE (?1='' OR h.evento=?1) ORDER BY h.visto_en DESC",
    )?;
    let mut filas = consulta.query([evento])?;
    let mut salida = Vec::new();
    while let Some(r) = filas.next()? {
        if salida.len() >= limite {
            break;
        }
        let mac: String = r.get(0)?;
        let ip: String = r.get(1)?;
        let nombre: Option<String> = r.get(4)?;
        let anterior: Option<String> = r.get(7)?;
        // El filtro va aquí y no en SQL: lower() de SQLite no convierte Ñ ni tildes.
        let contiene = |v: &str| v.to_lowercase().contains(texto);
        if !(texto.is_empty()
            || contiene(&mac)
            || contiene(&ip)
            || nombre.as_deref().is_some_and(contiene)
            || anterior.as_deref().is_some_and(contiene))
        {
            continue;
        }
        salida.push(json!({
            "mac": mac,
            "ip": ip,
            "fabricante": r.get::<_, Option<String>>(2)?,
            "confiable": r.get::<_, i64>(3)?,
            "nombre": nombre,
            "evento": r.get::<_, String>(5)?,
            "fecha": r.get::<_, Option<String>>(6)?,
        }));
    }
    Ok(salida)
}

pub async fn limpiar(State(app): State<Estado>, Extension(s): Extension<Sesion>) -> Respuesta {
    autorizado(&s)?;
    app.db.conectar()?.execute("DELETE FROM historial_dispositivos", [])?;
    ok(json!({ "success": true }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn busca_por_mac_ip_o_nombre() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE historial_dispositivos(mac,ip,fabricante,confiable,nombre,visto_en,evento);
             CREATE TABLE nombres_dispositivos(mac,nombre);
             INSERT INTO historial_dispositivos VALUES('aa:01','10.0.0.5','f',0,NULL,unixepoch(),'conectado');
             INSERT INTO historial_dispositivos VALUES('bb:02','10.0.0.9','f',0,'Viejo',unixepoch(),'desconectado');
             INSERT INTO nombres_dispositivos VALUES('aa:01','Cámara Ñu');",
        )
        .unwrap();
        let n = |q: &str| consultar(&c, q, "", 10).unwrap().len();
        assert_eq!((n("aa:"), n("0.0.9"), n("cámara ñ"), n("viejo"), n("nada"), n("")), (1, 1, 1, 1, 0, 2));
    }
}
