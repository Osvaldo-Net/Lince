"""Consulta y borrado del historial."""
from flask import Blueprint, jsonify, request, session
from db import get_db

bp = Blueprint("historial", __name__)

# ── Historial ────────────────────────────────────────────────────────────────
@bp.route('/api/historial')
def api_historial():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    mac    = request.args.get("mac", "").lower()
    evento = request.args.get("evento", "").lower()
    limit  = min(int(request.args.get("limit", 100)), 500)
    db     = get_db()
    # FIX: construcción de WHERE completamente parametrizada (sin f-string con datos)
    clauses = []
    params  = []
    if mac:
        clauses.append("mac=?"); params.append(mac)
    if evento in ("conectado", "desconectado"):
        clauses.append("evento=?"); params.append(evento)
    where_sql = ("WHERE " + " AND ".join(clauses)) if clauses else ""
    params.append(limit)
    rows = db.execute(
        f"SELECT mac,ip,fabricante,confiable,nombre,evento,"
        f"datetime(visto_en,'unixepoch','localtime') AS fecha "
        f"FROM historial_dispositivos {where_sql} ORDER BY visto_en DESC LIMIT ?",
        params
    ).fetchall()
    db.close()
    return jsonify([dict(r) for r in rows])

@bp.route('/api/historial/limpiar', methods=['POST'])
def api_historial_limpiar():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    db = get_db()
    db.execute("DELETE FROM historial_dispositivos")
    db.commit(); db.close()
    return jsonify({"success": True})
