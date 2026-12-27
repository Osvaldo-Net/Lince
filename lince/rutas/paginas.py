"""Páginas HTML de la aplicación."""
from flask import Blueprint, redirect, render_template, session
from .. import escaner
from ..datos import get_session_timeout, obtener_confiables_con_nombre

bp = Blueprint("paginas", __name__)

def mostrar(plantilla, pagina, **datos):
    if 'usuario' not in session:
        return redirect('/login')
    return render_template(plantilla,
        pagina=pagina,
        session_timeout=get_session_timeout(),
        usuario_actual=session.get("usuario", ""),
        **datos
    )

@bp.route('/')
def index():
    return mostrar("index.html", "inicio", dispositivos=escaner.leer_cache())

@bp.route('/confiables')
def confiables():
    return mostrar("paginas/confiables.html", "confiables", lista_confiables=obtener_confiables_con_nombre())

@bp.route('/perfil')
def perfil():
    return mostrar("paginas/perfil.html", "perfil")

@bp.route('/configuracion')
def configuracion():
    return mostrar("paginas/configuracion.html", "configuracion")

@bp.route('/notificaciones')
def notificaciones():
    return mostrar("paginas/notificaciones.html", "notificaciones")
