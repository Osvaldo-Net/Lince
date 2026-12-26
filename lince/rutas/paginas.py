"""Página principal."""
from flask import Blueprint, redirect, render_template, session
from .. import escaner
from ..datos import get_session_timeout, obtener_confiables_con_nombre

bp = Blueprint("paginas", __name__)

@bp.route('/')
def index():
    if 'usuario' not in session:
        return redirect('/login')
    devs = escaner.leer_cache()
    return render_template("index.html",
        dispositivos=devs,
        lista_confiables=obtener_confiables_con_nombre(),
        session_timeout=get_session_timeout(),
        usuario_actual=session.get("usuario", "")
    )
