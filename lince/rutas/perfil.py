"""Perfil del usuario."""
from flask import Blueprint, jsonify, request, session
from db import get_db

bp = Blueprint("perfil", __name__)

# ── Perfil ───────────────────────────────────────────────────────────────────
@bp.route('/api/perfil', methods=['GET'])
def api_perfil_get():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    db  = get_db()
    row = db.execute(
        "SELECT nombre_display FROM usuarios WHERE usuario=?",
        (session['usuario'],)
    ).fetchone()
    db.close()
    return jsonify({
        "usuario":        session['usuario'],
        # FIX: refleja cómo se inició ESTA sesión, no una columna fija de la
        # cuenta en la DB (ver comentario en /api/cambiar-credenciales).
        "auth_provider":  session.get("auth_method", "local"),
        "nombre_display": row["nombre_display"] if row and row["nombre_display"] else ""
    })

@bp.route('/api/perfil', methods=['POST'])
def api_perfil_set():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    # FIX: el nombre para mostrar también lo gestiona el proveedor SSO
    # (se sincroniza automáticamente en cada login, ver login_sso_callback).
    if session.get("auth_method") == "sso":
        return jsonify({"success": False, "message_key": "profileSsoCredError"}), 403
    data   = request.get_json()
    nombre = data.get("nombre_display", "").strip()[:64]
    db     = get_db()
    db.execute(
        "UPDATE usuarios SET nombre_display=? WHERE usuario=?",
        (nombre, session['usuario'])
    )
    db.commit()
    db.close()
    return jsonify({"success": True, "nombre_display": nombre})
