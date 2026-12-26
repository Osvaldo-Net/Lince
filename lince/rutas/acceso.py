"""Login, logout, estado de sesión y cambio de credenciales."""
from flask import Blueprint, jsonify, redirect, render_template, request, session
import re, time
from auth import *
from ..config import *
from ..datos import get_session_timeout
from ..extensiones import csrf, limiter
from ..registro import registrar_log
from ..sesion import cambio_credenciales_pendiente

bp = Blueprint("acceso", __name__)

# ── Auth ─────────────────────────────────────────────────────────────────────
@bp.route("/logout")
def logout():
    usuario = session.get("usuario")
    session.clear()
    registrar_log(f"Usuario {usuario} cerro sesion")
    return redirect("/login")

@bp.route("/login", methods=["GET", "POST"])
@limiter.limit("10 per minute; 30 per hour")   # FIX #2: rate limit en login
@csrf.exempt                                    # login no tiene sesión previa que proteger
def login():
    timeout    = request.args.get("timeout")
    sso_error  = request.args.get("error")

    if request.method == "POST":
        # FIX: si el login local está desactivado, no procesar el POST
        # aunque alguien lo mande directo (curl, formulario guardado, etc.).
        if DISABLE_LOCAL_LOGIN:
            registrar_log("Intento de login local bloqueado (DISABLE_LOCAL_LOGIN=true)")
            return redirect("/login")
        usuario    = request.form["usuario"]
        contrasena = request.form["contrasena"]
        if verificar_login(usuario, contrasena):
            session["usuario"]       = usuario
            session["ultimo_acceso"] = time.time()
            session.permanent        = True
            # FIX: el bloqueo de "cambiar credenciales" ahora depende de
            # CÓMO se inició esta sesión, no de cómo se creó la cuenta en
            # la DB. Así, una cuenta que existía como local pero entró por
            # SSO esta vez queda bloqueada solo en esta sesión, sin importar
            # su historial (evita el caso de cuentas "heredadas").
            session["auth_method"]   = "local"
            registrar_log(f"Login exitoso: {usuario}")
            # FIX: ya no se compara contra una contraseña fija ("admin").
            # Se usa el flag debe_cambiar_credenciales, que se marca al
            # crear el usuario con contraseña aleatoria y se limpia en
            # cuanto el usuario cambia sus credenciales.
            if debe_cambiar_credenciales(usuario):
                return redirect("/cambiar-credenciales")
            return redirect("/")
        registrar_log(f"Login fallido para: {usuario}")
        # FIX i18n: se pasa un flag, no el texto fijo en español — el
        # mensaje real vive en login.html como data-i18n y lo traduce
        # i18n.js en el navegador según el idioma guardado.
        return render_template(
            "login.html", error=True,
            oidc_enabled=OIDC_ENABLED, disable_local_login=DISABLE_LOCAL_LOGIN
        )

    return render_template(
        "login.html",
        timeout=timeout,
        sso_error=bool(sso_error),
        oidc_enabled=OIDC_ENABLED,
        disable_local_login=DISABLE_LOCAL_LOGIN
    )

@bp.route("/api/sesion")
def api_sesion():
    """Segundos que quedan de sesión. Con X-Lince-Auto no la renueva."""
    if "usuario" not in session:
        return jsonify({"error": "No autorizado"}), 401
    timeout = get_session_timeout()
    restante = timeout - (time.time() - session.get("ultimo_acceso", 0))
    return jsonify({"restante": max(0, int(restante)), "total": timeout})

@bp.route("/cambiar-credenciales", methods=["GET", "POST"])
def cambiar_credenciales():
    if "usuario" not in session:
        return redirect("/login")
    # Esta pantalla no pide la contraseña actual, así que solo sirve para el
    # cambio obligatorio inicial. Los demás cambios van por el panel de perfil
    # (/api/cambiar-credenciales), que sí la exige.
    if not cambio_credenciales_pendiente():
        return redirect("/")
    if request.method == "POST":
        nuevo_usuario = request.form["nuevo_usuario"].strip().lower()
        nueva         = request.form["nueva_contrasena"]
        confirmar     = request.form["confirmar_contrasena"]
        if not re.match(r"^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$", nuevo_usuario):
            return render_template("cambiar_credenciales.html", error="El usuario debe ser un correo válido")
        if nueva != confirmar:
            return render_template("cambiar_credenciales.html", error="Las contraseñas no coinciden")
        if not es_contrasena_segura(nueva):
            return render_template("cambiar_credenciales.html", error="La contraseña no cumple los requisitos")
        cambiar_usuario(session["usuario"], nuevo_usuario)
        cambiar_contrasena_usuario(nuevo_usuario, nueva)
        # FIX: limpiar el flag que forzaba este cambio, ya con el usuario
        # y contraseña definitivos (nuevo_usuario, que puede diferir del
        # usuario original si también cambió el correo).
        limpiar_flag_cambio_credenciales(nuevo_usuario)
        session["usuario"] = nuevo_usuario
        return redirect("/")
    return render_template("cambiar_credenciales.html")

@bp.route('/api/cambiar-credenciales', methods=['POST'])
def api_cambiar_credenciales():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401

    # FIX: el bloqueo depende de cómo se inició ESTA sesión (session["auth_method"]),
    # no de una columna fija en la DB. Así, una cuenta que existía como local
    # pero inició sesión por SSO esta vez queda bloqueada correctamente en esta
    # sesión, sin importar si la cuenta "nació" local o sso.
    if session.get("auth_method") == "sso":
        return jsonify({"success": False, "message_key": "profileSsoCredError"}), 403

    data              = request.get_json()
    nuevo_usuario     = data.get("nuevo_usuario", "").strip().lower()
    nueva             = data.get("nueva_contrasena", "")
    confirmar         = data.get("confirmar_contrasena", "")
    contrasena_actual = data.get("contrasena_actual", "")

    if not verificar_login(session["usuario"], contrasena_actual):
        return jsonify({"success": False, "message": "La contraseña actual es incorrecta"})
    if nuevo_usuario and not re.match(r"^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$", nuevo_usuario):
        return jsonify({"success": False, "message": "El correo no tiene un formato válido"})
    if nueva:
        if nueva != confirmar:
            return jsonify({"success": False, "message": "Las contraseñas nuevas no coinciden"})
        if not es_contrasena_segura(nueva):
            return jsonify({"success": False, "message": "La contraseña no cumple los requisitos de seguridad"})

    usuario_actual = session["usuario"]
    if nuevo_usuario and nuevo_usuario != usuario_actual:
        cambiar_usuario(usuario_actual, nuevo_usuario)
        session["usuario"] = nuevo_usuario
        usuario_actual = nuevo_usuario
    if nueva:
        cambiar_contrasena_usuario(usuario_actual, nueva)
    # FIX: si esta pantalla es la que estaba forzando el cambio inicial
    # (usuario recién creado con contraseña aleatoria), limpiar el flag.
    limpiar_flag_cambio_credenciales(usuario_actual)

    return jsonify({"success": True, "usuario": usuario_actual})
