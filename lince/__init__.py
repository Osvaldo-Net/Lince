"""Lince: monitorización de la red local."""
import os
from flask import Flask, jsonify
from auth import iniciar_archivo_usuarios

from .extensiones import csrf, limiter
from .proxy import PROXIES_CONFIABLES, ProxyConfiable
from .registro import configurar_log
from .rutas import registrar_rutas
from .seguridad import configurar_cabeceras, configurar_oidc
from .sesion import registrar_hooks

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

def crear_app():
    app = Flask(__name__,
                template_folder=os.path.join(RAIZ, "templates"),
                static_folder=os.path.join(RAIZ, "static"))
    app.wsgi_app = ProxyConfiable(app.wsgi_app, PROXIES_CONFIABLES)

    # FIX #1: SECRET_KEY sin fallback débil — falla explícitamente si no está definida
    secret = os.environ.get("SECRET_KEY")
    if not secret:
        raise RuntimeError("SECRET_KEY no definida en variables de entorno. "
                           "Genera una con: openssl rand -hex 32")
    app.secret_key = secret

    csrf.init_app(app)
    limiter.init_app(app)

    @app.errorhandler(429)
    def rate_limit_handler(e):
        return jsonify({
            "success": False,
            "message": "Demasiadas solicitudes. Esperá un momento e intentá de nuevo."
        }), 429

    configurar_log()
    configurar_cabeceras(app)
    configurar_oidc(app)
    iniciar_archivo_usuarios()
    registrar_hooks(app)
    registrar_rutas(app)
    return app
