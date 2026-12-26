"""Comprobaciones antes de cada petición: expiración y cambio obligatorio."""
import time
from datetime import timedelta
from flask import current_app as app, jsonify, redirect, request, session
from auth import debe_cambiar_credenciales
from .datos import get_session_timeout

# ── Session timeout ──────────────────────────────────────────────────────────
def verificar_sesion_timeout():
    rutas_publicas = ("/login", "/static")
    if any(request.path.startswith(r) for r in rutas_publicas):
        return
    if "usuario" in session:
        ultimo  = session.get("ultimo_acceso", 0)
        ahora   = time.time()
        timeout = get_session_timeout()
        if ahora - ultimo > timeout:
            session.clear()
            if request.path.startswith("/api/"):
                return jsonify({"error": "Sesión expirada"}), 401
            return redirect("/login?timeout=1")
        # Las consultas automáticas de la página no cuentan como actividad.
        if not request.headers.get("X-Lince-Auto"):
            session["ultimo_acceso"] = ahora
        session.permanent = True
        app.permanent_session_lifetime = timedelta(seconds=timeout)

# ── Cambio obligatorio de credenciales ───────────────────────────────────────
def cambio_credenciales_pendiente():
    """True si la sesión local todavía usa la contraseña temporal."""
    return (
        "usuario" in session
        and session.get("auth_method") != "sso"
        and debe_cambiar_credenciales(session["usuario"])
    )

def exigir_cambio_credenciales():
    # /api/idioma se permite porque la pantalla de cambio tiene selector de idioma.
    permitidas = ("/cambiar-credenciales", "/logout", "/login", "/api/idioma")
    if request.path in permitidas or request.path.startswith(("/static/", "/login/")):
        return
    if not cambio_credenciales_pendiente():
        return
    if request.path.startswith("/api/"):
        return jsonify({"error": "Debes cambiar tus credenciales"}), 403
    return redirect("/cambiar-credenciales")

def registrar_hooks(app):
    app.before_request(verificar_sesion_timeout)
    app.before_request(exigir_cambio_credenciales)
