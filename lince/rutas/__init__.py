"""Blueprints de la aplicación."""
from . import acceso, configuracion, dispositivos, historial, paginas, perfil, sso

def registrar_rutas(app):
    for modulo in (acceso, sso, paginas, dispositivos, historial, perfil, configuracion):
        app.register_blueprint(modulo.bp)
