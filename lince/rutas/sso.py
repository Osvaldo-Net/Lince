"""Inicio de sesión con SSO / OIDC."""
from flask import Blueprint, redirect, session, url_for
import bcrypt, logging, secrets, time
from db import get_db
from .. import extensiones
from ..config import *
from ..extensiones import csrf
from ..registro import registrar_log

bp = Blueprint("sso", __name__)

# ── SSO / OIDC ─────────────────────────────────────────────────────────────────
def obtener_usuario_por_email(email):
    db  = get_db()
    row = db.execute("SELECT * FROM usuarios WHERE usuario=?", (email,)).fetchone()
    db.close()
    return row

def crear_usuario_sso(email, nombre_display=""):
    """Crea un usuario local para alguien que entra por primera vez vía SSO.
    La contraseña se guarda como un hash aleatorio inutilizable: este usuario
    solo puede entrar por SSO, nunca con el formulario de usuario/contraseña.
    auth_provider='sso' bloquea también el cambio de credenciales locales
    (ver api_cambiar_credenciales)."""
    password_inutilizable = bcrypt.hashpw(secrets.token_hex(32).encode(), bcrypt.gensalt(12)).decode()
    db = get_db()
    db.execute(
        "INSERT INTO usuarios(usuario, contrasena, rol, nombre_display, auth_provider) VALUES(?,?,?,?,?)",
        (email, password_inutilizable, "admin", nombre_display, "sso")
    )
    db.commit(); db.close()

def guardar_nombre_display(email, nombre):
    """Helper compartido: usado tanto por el guardado manual desde el panel
    de perfil (cuenta local) como por la sincronización automática en cada
    login SSO."""
    db = get_db()
    db.execute("UPDATE usuarios SET nombre_display=? WHERE usuario=?", (nombre, email))
    db.commit(); db.close()

def _sso_redirect_uri():
    """Arma el redirect_uri del callback. Prioriza PUBLIC_URL (explícito y
    confiable) sobre url_for(_external=True) (depende de que el reverse
    proxy reenvíe X-Forwarded-Host/Proto correctamente vía ProxyFix)."""
    if PUBLIC_URL:
        return f"{PUBLIC_URL}/login/sso/callback"
    return url_for("sso.login_sso_callback", _external=True)

@bp.route("/login/sso")
@csrf.exempt
def login_sso():
    if not OIDC_ENABLED:
        return redirect("/login")
    try:
        redirect_uri = _sso_redirect_uri()
        return extensiones.oauth.oidc.authorize_redirect(redirect_uri)
    except Exception as e:
        # FIX: nunca un 500 crudo al usuario — se loguea el detalle real
        # (útil para diagnosticar issuer mal configurado, IdP caído, etc.)
        # y se redirige al login con un mensaje traducible.
        logging.getLogger("accesos").error("SSO: fallo al iniciar el flujo OIDC: %s", str(e), exc_info=True)
        return redirect("/login?error=1")

@bp.route("/login/sso/callback")
@csrf.exempt
def login_sso_callback():
    if not OIDC_ENABLED:
        return redirect("/login")
    try:
        token    = extensiones.oauth.oidc.authorize_access_token()
        userinfo = token.get("userinfo") or extensiones.oauth.oidc.userinfo(token=token)
    except Exception as e:
        logging.getLogger("accesos").error("SSO: fallo en callback (token/userinfo): %s", str(e), exc_info=True)
        return redirect("/login?error=1")

    email = (userinfo.get("email") or "").strip().lower()
    if not email:
        # FIX: loguear qué claims sí llegaron, para saber de un vistazo si es
        # un tema de scopes/claims_policy en el IdP o de datos del usuario.
        registrar_log(f"SSO: el proveedor no devolvió email. Claims recibidos: {list(userinfo.keys())}")
        return redirect("/login?error=1")

    if OIDC_ALLOWED_EMAILS and email not in OIDC_ALLOWED_EMAILS:
        registrar_log(f"SSO: correo no autorizado: {email}")
        return redirect("/login?error=1")

    try:
        usuario_db = obtener_usuario_por_email(email)
        nombre_sso = userinfo.get("name") or userinfo.get("given_name") or ""
        if not usuario_db:
            if not OIDC_AUTO_CREATE:
                registrar_log(f"SSO: intento de login para {email} sin cuenta local (auto-create desactivado)")
                return redirect("/login?error=1")
            crear_usuario_sso(email, nombre_sso)
            registrar_log(f"SSO: usuario nuevo creado automáticamente: {email}")
        elif nombre_sso:
            # FIX: sincronizar el nombre en cada login SSO (no solo al crear
            # la cuenta), así si lo cambias en Authelia/Authentik/Keycloak
            # se refleja aquí automáticamente. Solo si el IdP mandó un
            # nombre; si no manda nada, se conserva el que ya estaba.
            guardar_nombre_display(email, nombre_sso)
    except Exception as e:
        logging.getLogger("accesos").error("SSO: error creando/consultando usuario %s: %s", email, str(e), exc_info=True)
        return redirect("/login?error=1")

    # Misma inicialización de sesión que el login local
    session["usuario"]       = email
    session["ultimo_acceso"] = time.time()
    session.permanent        = True
    # FIX: bandera por sesión (no por cuenta) — ver comentario equivalente
    # en el login local. Esto es lo que realmente bloquea el cambio de
    # credenciales durante esta sesión, sin importar si el correo ya
    # existía como cuenta local antes de configurar el SSO.
    session["auth_method"]   = "sso"
    registrar_log(f"Login SSO exitoso: {email}")
    return redirect("/")
