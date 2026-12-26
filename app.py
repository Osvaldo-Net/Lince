from auth import *
from flask import Flask, render_template, request, redirect, session, jsonify, url_for
from flask_wtf.csrf import CSRFProtect
from flask_limiter import Limiter
from flask_limiter.util import get_remote_address
from flask_talisman import Talisman
from werkzeug.middleware.proxy_fix import ProxyFix
from datetime import datetime, timedelta
from logging.handlers import RotatingFileHandler
import subprocess, re, os, socket, threading, time, requests, logging, secrets, ipaddress
from db import get_db

CACHE_INTERVALO   = 120
HISTORIAL_DIAS    = 30
DEFAULT_SESSION   = 8 * 3600

CACHE_RESULTADO   = []
_cache_lock       = threading.Lock()
_escaneo_lock     = threading.Lock()
_estado_anterior  = {}
_ausencias        = {}
ESCANEOS_PARA_DESCONECTAR = 2
_intervalo_actual = CACHE_INTERVALO

# ── SSO / OIDC (self-hosted: Authentik, Keycloak, Authelia, etc.) ────────────
# Se activa solo si las 3 variables están presentes. Si faltan, el botón de
# SSO no aparece y el login local sigue funcionando exactamente igual.
_issuer_raw = os.environ.get("OIDC_ISSUER", "").rstrip("/")
# FIX: normaliza el issuer por si el usuario ya incluyó el sufijo del
# discovery endpoint (error común, causa 404 por URL duplicada).
for _suf in ("/.well-known/openid-configuration",):
    if _issuer_raw.endswith(_suf):
        _issuer_raw = _issuer_raw[: -len(_suf)]
OIDC_ISSUER        = _issuer_raw
OIDC_CLIENT_ID     = os.environ.get("OIDC_CLIENT_ID", "")
OIDC_CLIENT_SECRET = os.environ.get("OIDC_CLIENT_SECRET", "")
OIDC_ENABLED       = bool(OIDC_ISSUER and OIDC_CLIENT_ID and OIDC_CLIENT_SECRET)
# Si es True, un usuario que llega por SSO y no existe aún en la tabla
# `usuarios` se crea automáticamente (típico en un homelab de un solo admin).
# Si es False, debe existir previamente un usuario con ese correo.
# Correos autorizados a entrar por SSO, separados por comas. Vacío = sin filtro.
OIDC_ALLOWED_EMAILS = {
    c.strip().lower() for c in os.environ.get("OIDC_ALLOWED_EMAILS", "").split(",") if c.strip()
}
# Sin definir (o vacío, como lo entrega docker compose): solo se crean cuentas
# automáticamente si hay una lista de correos que limite quién puede entrar.
OIDC_AUTO_CREATE   = (
    os.environ.get("OIDC_AUTO_CREATE") or ("true" if OIDC_ALLOWED_EMAILS else "false")
).strip().lower() == "true"
# FIX: dominio público explícito para armar el redirect_uri del callback.
# Más confiable que depender de que el reverse proxy reenvíe X-Forwarded-*
# correctamente. Ejemplo: https://lince.netosval.site (sin barra al final).
PUBLIC_URL = os.environ.get("PUBLIC_URL", "").rstrip("/")
# Si es True, oculta el formulario de usuario/contraseña y bloquea el POST
# a /login — solo queda disponible el botón de SSO. Requiere OIDC_ENABLED.
DISABLE_LOCAL_LOGIN = os.environ.get("DISABLE_LOCAL_LOGIN", "false").lower() == "true"
# FIX de seguridad: si el SSO no quedó realmente activo (faltan variables,
# error de config), IGNORAR el pedido de desactivar el login local. Evita
# quedarte sin ninguna forma de entrar a la app por una mala configuración.
if DISABLE_LOCAL_LOGIN and not OIDC_ENABLED:
    logging.getLogger("accesos").warning(
        "DISABLE_LOCAL_LOGIN=true pero OIDC no está activo (faltan variables OIDC_*). "
        "Se ignora y se mantiene el login local para evitar quedarte sin acceso."
    )
    DISABLE_LOCAL_LOGIN = False

# ── Validación de MAC ────────────────────────────────────────────────────────
MAC_REGEX = re.compile(r"^([0-9a-f]{2}:){5}[0-9a-f]{2}$")

def mac_valida(mac: str) -> bool:
    return bool(MAC_REGEX.match(mac.lower()))

# ── Plantillas de alertas (multi-idioma) ──────────────────────────────────────
ALERT_TEMPLATES = {
    "es": "⚠️ NUEVO DISPOSITIVO\nIP: {ip}\nMAC: {mac}\nFAB: {fab}",
    "en": "⚠️ NEW DEVICE\nIP: {ip}\nMAC: {mac}\nVENDOR: {fab}",
    "fr": "⚠️ NOUVEL APPAREIL\nIP: {ip}\nMAC: {mac}\nFABRICANT: {fab}",
}

TEST_MESSAGES = {
    "es": "✅ Lince: conexión de prueba exitosa",
    "en": "✅ Lince: test connection successful",
    "fr": "✅ Lince : connexion de test réussie",
}

# ── App ──────────────────────────────────────────────────────────────────────
app = Flask(__name__)

# Los headers X-Forwarded-* solo se aceptan si la conexión viene de un proxy
# de confianza. Si no, cualquiera que llegue directo al puerto 5555 podría
# falsificar su IP (X-Forwarded-For) y saltarse el límite de intentos de login.
# TRUSTED_PROXIES: IPs o redes CIDR separadas por comas.
PROXIES_CONFIABLES = [
    ipaddress.ip_network(p.strip(), strict=False)
    for p in (os.environ.get("TRUSTED_PROXIES") or "127.0.0.1,::1").split(",")
    if p.strip()
]

class ProxyConfiable:
    """Aplica ProxyFix solo a las peticiones de un proxy de confianza."""
    def __init__(self, wsgi_app, redes):
        self.directo = wsgi_app
        self.proxy   = ProxyFix(wsgi_app, x_for=1, x_proto=1, x_host=1, x_prefix=1)
        self.redes   = redes

    def __call__(self, environ, start_response):
        try:
            ip = ipaddress.ip_address(environ.get("REMOTE_ADDR", ""))
        except ValueError:
            return self.directo(environ, start_response)
        destino = self.proxy if any(ip in red for red in self.redes) else self.directo
        return destino(environ, start_response)

app.wsgi_app = ProxyConfiable(app.wsgi_app, PROXIES_CONFIABLES)

# FIX #1: SECRET_KEY sin fallback débil — falla explícitamente si no está definida
secret = os.environ.get("SECRET_KEY")
if not secret:
    raise RuntimeError("SECRET_KEY no definida en variables de entorno. "
                       "Genera una con: openssl rand -hex 32")
app.secret_key = secret

# FIX #3: Protección CSRF global para todos los formularios y peticiones POST
csrf = CSRFProtect(app)

# FIX #2: Rate limiting global — /login tiene límite estricto
limiter = Limiter(
    get_remote_address,
    app=app,
    default_limits=[],          # sin límite global por defecto
    storage_uri="memory://"
)

# FIX: respuesta consistente (JSON) cuando se excede cualquier límite de
# tasa, en vez del 429 genérico que devuelve Flask-Limiter por defecto.
@app.errorhandler(429)
def rate_limit_handler(e):
    return jsonify({
        "success": False,
        "message": "Demasiadas solicitudes. Esperá un momento e intentá de nuevo."
    }), 429

# FIX #6: Encabezados de seguridad HTTP
# CSP ajustada a los recursos externos que realmente usa la app:
#   - cdn.tailwindcss.com  (framework CSS/JS)
#   - cdn.jsdelivr.net     (flag-icons CSS)
#   - fonts.googleapis.com (hoja de estilos Geist)
#   - fonts.gstatic.com    (archivos woff2)
#   - unpkg.com            (lucide icons)
_form_action = "'self'"
if OIDC_ENABLED:
    # El navegador hace un submit/redirect de nivel top-level hacia el IdP
    # durante el flujo OIDC; form-action debe permitirlo explícitamente.
    from urllib.parse import urlparse
    _issuer_origin = f"{urlparse(OIDC_ISSUER).scheme}://{urlparse(OIDC_ISSUER).netloc}"
    _form_action = f"'self' {_issuer_origin}"

Talisman(
    app,
    force_https=False,
    content_security_policy={
        "default-src": "'self'",
        "script-src": (
            "'self' 'unsafe-inline' "
            "https://cdn.tailwindcss.com "
            "https://unpkg.com"
        ),
        "style-src": (
            "'self' 'unsafe-inline' "
            "https://cdn.jsdelivr.net "
            "https://fonts.googleapis.com"
        ),
        "font-src": (
            "'self' "
            "https://fonts.gstatic.com "
            "https://cdn.jsdelivr.net"
        ),
        "img-src": "'self' data: https://cdn.jsdelivr.net",
        "connect-src": "'self' https://unpkg.com",
        "form-action": _form_action,
    },
    content_security_policy_nonce_in=[],
    frame_options="DENY",
    referrer_policy="strict-origin-when-cross-origin"
)

# ── Cliente OIDC (Authlib) ────────────────────────────────────────────────────
oauth = None
if OIDC_ENABLED:
    from authlib.integrations.flask_client import OAuth
    oauth = OAuth(app)
    oauth.register(
        name="oidc",
        server_metadata_url=f"{OIDC_ISSUER}/.well-known/openid-configuration",
        client_id=OIDC_CLIENT_ID,
        client_secret=OIDC_CLIENT_SECRET,
        client_kwargs={
            "scope": "openid email profile",
            # FIX: Authelia (y buenas prácticas OIDC en general) exige PKCE.
            # Authlib genera y valida el code_verifier/code_challenge
            # automáticamente una vez se declara este método.
            "code_challenge_method": "S256",
        },
    )
    logging.getLogger("accesos").info(f"SSO/OIDC habilitado. Issuer: {OIDC_ISSUER}")
    if OIDC_AUTO_CREATE and not OIDC_ALLOWED_EMAILS:
        logging.getLogger("accesos").warning(
            "OIDC_AUTO_CREATE=true sin OIDC_ALLOWED_EMAILS: cualquier usuario de tu "
            "proveedor de identidad puede entrar como admin."
        )

# FIX: crea el usuario admin por defecto con contraseña ALEATORIA (no una
# fija en el código). La contraseña se imprime una sola vez en la salida
# estándar (visible con `docker compose logs` o en consola) y se fuerza su
# cambio en el primer login vía el flag debe_cambiar_credenciales.
iniciar_archivo_usuarios()

# FIX #5: Log con rotación para evitar disco lleno
logger  = logging.getLogger("accesos")
logger.setLevel(logging.INFO)
handler = RotatingFileHandler(
    "data/accesos.log",
    maxBytes=5 * 1024 * 1024,   # 5 MB por archivo
    backupCount=3               # mantiene hasta 4 archivos (actual + 3 backups)
)
logger.addHandler(handler)

# FIX: también mandar estos logs a stdout/stderr, para poder verlos con
# `docker compose logs` sin tener que entrar al contenedor a leer el archivo.
_console_handler = logging.StreamHandler()
_console_handler.setFormatter(logging.Formatter("%(asctime)s %(levelname)s [%(name)s] %(message)s"))
logger.addHandler(_console_handler)

def registrar_log(m): logger.info(m)

# ── Config ───────────────────────────────────────────────────────────────────
def obtener_config(clave, defecto=""):
    db  = get_db()
    row = db.execute("SELECT valor FROM configuracion WHERE clave=?", (clave,)).fetchone()
    db.close()
    return row["valor"] if row else defecto

def guardar_config(clave, valor):
    db = get_db()
    db.execute(
        "INSERT INTO configuracion(clave,valor) VALUES(?,?) "
        "ON CONFLICT(clave) DO UPDATE SET valor=excluded.valor",
        (clave, str(valor))
    )
    db.commit(); db.close()

def get_session_timeout():
    try:
        return int(obtener_config("session_timeout", str(DEFAULT_SESSION)))
    except Exception:
        return DEFAULT_SESSION

def get_telegram_config():
    # FIX: preferir variables de entorno sobre la DB para tokens sensibles
    token = os.getenv("TELEGRAM_BOT_TOKEN") or obtener_config("telegram_token", "")
    chat  = os.getenv("TELEGRAM_CHAT_ID")   or obtener_config("telegram_chat_id", "")
    return token, chat

def get_intervalo():
    global _intervalo_actual
    try:
        _intervalo_actual = int(obtener_config("intervalo_monitoreo", str(CACHE_INTERVALO)))
    except Exception:
        _intervalo_actual = CACHE_INTERVALO
    return _intervalo_actual

def get_idioma_alertas():
    """Idioma usado para las alertas de Telegram. Se guarda por separado
    del idioma de la interfaz (que vive en localStorage del navegador),
    porque el hilo de escaneo en segundo plano no tiene acceso a eso."""
    idioma = obtener_config("idioma_alertas", "es")
    return idioma if idioma in ALERT_TEMPLATES else "es"

# ── Session timeout ──────────────────────────────────────────────────────────
@app.before_request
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

@app.route("/api/sesion")
def api_sesion():
    """Segundos que quedan de sesión. Con X-Lince-Auto no la renueva."""
    if "usuario" not in session:
        return jsonify({"error": "No autorizado"}), 401
    timeout = get_session_timeout()
    restante = timeout - (time.time() - session.get("ultimo_acceso", 0))
    return jsonify({"restante": max(0, int(restante)), "total": timeout})

# ── Cambio obligatorio de credenciales ───────────────────────────────────────
def cambio_credenciales_pendiente():
    """True si la sesión local todavía usa la contraseña temporal."""
    return (
        "usuario" in session
        and session.get("auth_method") != "sso"
        and debe_cambiar_credenciales(session["usuario"])
    )

@app.before_request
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

# ── Auth ─────────────────────────────────────────────────────────────────────
@app.route("/logout")
def logout():
    usuario = session.get("usuario")
    session.clear()
    registrar_log(f"Usuario {usuario} cerro sesion")
    return redirect("/login")

@app.route("/login", methods=["GET", "POST"])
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
    import bcrypt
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
    return url_for("login_sso_callback", _external=True)

@app.route("/login/sso")
@csrf.exempt
def login_sso():
    if not OIDC_ENABLED:
        return redirect("/login")
    try:
        redirect_uri = _sso_redirect_uri()
        return oauth.oidc.authorize_redirect(redirect_uri)
    except Exception as e:
        # FIX: nunca un 500 crudo al usuario — se loguea el detalle real
        # (útil para diagnosticar issuer mal configurado, IdP caído, etc.)
        # y se redirige al login con un mensaje traducible.
        logging.getLogger("accesos").error("SSO: fallo al iniciar el flujo OIDC: %s", str(e), exc_info=True)
        return redirect("/login?error=1")

@app.route("/login/sso/callback")
@csrf.exempt
def login_sso_callback():
    if not OIDC_ENABLED:
        return redirect("/login")
    try:
        token    = oauth.oidc.authorize_access_token()
        userinfo = token.get("userinfo") or oauth.oidc.userinfo(token=token)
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

@app.route("/cambiar-credenciales", methods=["GET", "POST"])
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

@app.route('/api/cambiar-credenciales', methods=['POST'])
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

# ── Helpers DB ───────────────────────────────────────────────────────────────
def obtener_confiables():
    db   = get_db()
    rows = db.execute("SELECT mac FROM mac_confiables").fetchall()
    db.close()
    return {r["mac"].lower() for r in rows}

def obtener_nombre(mac):
    db  = get_db()
    row = db.execute("SELECT nombre FROM nombres_dispositivos WHERE mac=?", (mac,)).fetchone()
    db.close()
    return row["nombre"] if row else None

def guardar_nombre(mac, nombre):
    db = get_db()
    db.execute(
        "INSERT INTO nombres_dispositivos(mac,nombre) VALUES(?,?) "
        "ON CONFLICT(mac) DO UPDATE SET nombre=excluded.nombre",
        (mac, nombre)
    )
    db.commit(); db.close()

def obtener_vendor_cache(oui):
    db  = get_db()
    row = db.execute("SELECT fabricante FROM vendor_cache WHERE oui=?", (oui,)).fetchone()
    db.close()
    return row["fabricante"] if row else None

def guardar_vendor_cache(oui, fabricante):
    db = get_db()
    db.execute(
        "INSERT INTO vendor_cache(oui,fabricante) VALUES(?,?) "
        "ON CONFLICT(oui) DO UPDATE SET fabricante=excluded.fabricante",
        (oui, fabricante)
    )
    db.commit(); db.close()

def obtener_deteccion(mac):
    db  = get_db()
    row = db.execute("SELECT * FROM detecciones_mac WHERE mac=?", (mac,)).fetchone()
    db.close()
    return row

def guardar_deteccion(mac, count, notificado, ultima):
    db = get_db()
    db.execute(
        "INSERT INTO detecciones_mac(mac,count,notificado,ultima_vista) VALUES(?,?,?,?) "
        "ON CONFLICT(mac) DO UPDATE SET count=excluded.count,"
        "notificado=excluded.notificado,ultima_vista=excluded.ultima_vista",
        (mac, count, int(notificado), ultima)
    )
    db.commit(); db.close()

def eliminar_deteccion(mac):
    """Borra el historial de detección de un MAC. Se llama al marcarlo
    como confiable, para que si en el futuro se le quita la confianza,
    el conteo de detecciones empiece de cero y pueda volver a notificar
    (en vez de quedar marcado 'notificado' para siempre)."""
    db = get_db()
    db.execute("DELETE FROM detecciones_mac WHERE mac=?", (mac,))
    db.commit(); db.close()

def obtener_confiables_con_nombre():
    db   = get_db()
    rows = db.execute(
        "SELECT c.mac, n.nombre FROM mac_confiables c "
        "LEFT JOIN nombres_dispositivos n ON c.mac=n.mac ORDER BY c.mac"
    ).fetchall()
    db.close()
    return rows

# ── Historial ────────────────────────────────────────────────────────────────
def guardar_historial(dispositivos, ahora):
    global _estado_anterior
    actuales = {d["mac"]: d for d in dispositivos}
    registros = [
        {**d, "evento": "conectado", "ahora": ahora}
        for mac, d in actuales.items() if mac not in _estado_anterior
    ]
    estado = dict(actuales)
    # Un dispositivo solo se da por desconectado tras faltar en varios
    # escaneos seguidos: un único fallo de nmap/ARP es habitual.
    for mac, d in _estado_anterior.items():
        if mac in actuales:
            _ausencias.pop(mac, None)
            continue
        _ausencias[mac] = _ausencias.get(mac, 0) + 1
        if _ausencias[mac] >= ESCANEOS_PARA_DESCONECTAR:
            registros.append({**d, "evento": "desconectado", "ahora": ahora})
            del _ausencias[mac]
        else:
            estado[mac] = d
    for mac in actuales:
        _ausencias.pop(mac, None)
    _estado_anterior = estado
    if not registros:
        return
    db = get_db()
    db.executemany(
        "INSERT INTO historial_dispositivos"
        "(mac,ip,fabricante,confiable,nombre,visto_en,evento) "
        "VALUES(:mac,:ip,:fabricante,:confiable,:nombre,:ahora,:evento)",
        registros
    )
    db.execute("DELETE FROM historial_dispositivos WHERE visto_en<?", (ahora - HISTORIAL_DIAS * 86400,))
    db.commit(); db.close()

# ── Fabricante ───────────────────────────────────────────────────────────────
def obtener_fabricante(mac):
    oui = mac.replace(":", "")[:6].upper()
    fab = obtener_vendor_cache(oui)
    if fab:
        return fab
    try:
        resp = requests.get(f"https://api.maclookup.app/v2/macs/{mac}", timeout=5)
        fab  = resp.json().get("company") or "Desconocido"
    except Exception:
        fab  = "Desconocido"
    if fab != "Desconocido":
        guardar_vendor_cache(oui, fab)
    return fab

# ── Escaneo ──────────────────────────────────────────────────────────────────
def obtener_red_local():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.connect(("8.8.8.8", 80))
        ip = s.getsockname()[0]
    return f"{ip}/24"

def escanear_red():
    red        = obtener_red_local()
    ahora      = time.time()
    confiables = obtener_confiables()

    # FIX #7: manejar TimeoutExpired en nmap — devuelve vacío si expira
    try:
        salida = subprocess.check_output(
            ["nmap", "-sn", "-PR", "-T3", "-n", red], timeout=60
        ).decode()
    except subprocess.TimeoutExpired:
        logging.getLogger("accesos").warning("nmap timeout en escaneo de red")
        return None
    except Exception as e:
        logging.getLogger("accesos").error("Error en nmap: %s", str(e))
        return None

    ips_vivas  = [l.split()[-1] for l in salida.splitlines() if "Nmap scan report for" in l]
    arp_table  = {}
    try:
        salida_arp = subprocess.check_output(["ip", "neigh", "show"]).decode()
        for linea in salida_arp.splitlines():
            if not any(s in linea.upper() for s in ["REACHABLE", "STALE", "DELAY", "PROBE", "PERMANENT"]):
                continue
            m = re.match(r"(\d+\.\d+\.\d+\.\d+)\s+dev\s+\S+\s+lladdr\s+([\da-f:]{17})", linea, re.I)
            if m:
                arp_table[m.group(1)] = m.group(2).lower()
    except Exception as e:
        logging.getLogger("accesos").warning("Error leyendo ARP: %s", str(e))

    dispositivos = []
    for ip in ips_vivas:
        mac = arp_table.get(ip)
        if not mac:
            continue
        fab       = obtener_fabricante(mac)
        confiable = mac in confiables
        nombre    = obtener_nombre(mac)
        dispositivos.append({"ip": ip, "mac": mac, "fabricante": fab, "confiable": confiable, "nombre": nombre})
        if not confiable:
            reg = obtener_deteccion(mac)
            if not reg:
                guardar_deteccion(mac, 1, False, ahora)
            else:
                count      = reg["count"] + 1
                notificado = reg["notificado"]
                guardar_deteccion(mac, count, notificado, ahora)
                if count >= 3 and not notificado:
                    if enviar_telegram(mac, ip, fab):
                        guardar_deteccion(mac, count, True, ahora)

    try:
        guardar_historial(dispositivos, ahora)
    except Exception as e:
        logging.getLogger("accesos").error("Error guardando historial: %s", str(e))
    return dispositivos

def enviar_telegram(mac, ip, fab):
    """Devuelve False solo si el envío falló y conviene reintentar."""
    token, chat = get_telegram_config()
    if not token or not chat:
        return True
    template = ALERT_TEMPLATES[get_idioma_alertas()]
    msg      = template.format(ip=ip, mac=mac, fab=fab)
    try:
        resp = requests.post(
            f"https://api.telegram.org/bot{token}/sendMessage",
            data={"chat_id": chat, "text": msg},
            timeout=5
        )
        if resp.json().get("ok"):
            return True
        motivo = f"HTTP {resp.status_code}"
    except Exception as e:
        # Solo el tipo: el texto de la excepción incluye la URL con el token.
        motivo = type(e).__name__
    logging.getLogger("accesos").warning("Alerta de Telegram no enviada (%s), se reintentará", motivo)
    return False

def actualizar_cache():
    """Escanea la red. Devuelve False si falló (se conserva el último resultado)."""
    global CACHE_RESULTADO
    with _escaneo_lock:   # evita dos escaneos a la vez (automático y manual)
        resultado = escanear_red()
        if resultado is None:
            return False
        with _cache_lock:
            CACHE_RESULTADO = resultado
    return True

def actualizar_confiable_cache(mac, confiable):
    """Actualiza solo el flag 'confiable' de un dispositivo ya presente en
    la caché en memoria, sin disparar un escaneo nmap completo de la red.
    Se usa en /api/agregar y /api/eliminar para responder al instante;
    el próximo ciclo del escaneo en segundo plano ya refresca todo lo demás."""
    global CACHE_RESULTADO
    with _cache_lock:
        for d in CACHE_RESULTADO:
            if d["mac"] == mac:
                d["confiable"] = confiable

def escaneo_background():
    while True:
        try:
            actualizar_cache()
        except Exception as e:
            logging.getLogger("accesos").error("Error en escaneo background: %s", str(e))
        time.sleep(get_intervalo())

# ── Rutas principales ────────────────────────────────────────────────────────
@app.route('/')
def index():
    if 'usuario' not in session:
        return redirect('/login')
    with _cache_lock:
        devs = list(CACHE_RESULTADO)
    return render_template("index.html",
        dispositivos=devs,
        lista_confiables=obtener_confiables_con_nombre(),
        session_timeout=get_session_timeout(),
        usuario_actual=session.get("usuario", "")
    )

@app.route('/api/scan')
@limiter.limit("60 per minute")   # FIX: límite generoso, solo lee la caché en memoria
def api_scan():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    with _cache_lock:
        return jsonify(list(CACHE_RESULTADO))

@app.route('/api/scan', methods=['POST'])
@limiter.limit("6 per minute")   # lanza nmap, puede tardar
def api_scan_ahora():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    if not actualizar_cache():
        return jsonify({"error": "No se pudo escanear la red"}), 502
    with _cache_lock:
        return jsonify(list(CACHE_RESULTADO))

# ── API MACs ─────────────────────────────────────────────────────────────────
@app.route('/api/agregar', methods=['POST'])
def api_agregar():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    # FIX #4: validar MAC antes de insertar en DB
    mac = request.json.get("mac", "").lower().strip()
    if not mac_valida(mac):
        return jsonify({"success": False, "message": "MAC no válida"}), 400
    db = get_db()
    db.execute("INSERT OR IGNORE INTO mac_confiables(mac) VALUES(?)", (mac,))
    db.commit(); db.close()
    # FIX rendimiento: antes llamaba a actualizar_cache() (nmap completo,
    # varios segundos). Ahora solo se actualiza el flag en memoria; el
    # escaneo en segundo plano ya se encarga de mantener todo lo demás
    # sincronizado en su próximo ciclo.
    actualizar_confiable_cache(mac, True)
    # FIX: limpiar detección previa para que, si en el futuro se quita la
    # confianza a este MAC, el conteo empiece de cero y sí pueda notificar
    # de nuevo (antes quedaba con notificado=True para siempre).
    eliminar_deteccion(mac)
    return jsonify({"success": True})

@app.route('/api/eliminar', methods=['POST'])
def api_eliminar():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    # FIX #4: validar MAC antes de operar en DB
    mac = request.json.get("mac", "").lower().strip()
    if not mac_valida(mac):
        return jsonify({"success": False, "message": "MAC no válida"}), 400
    db = get_db()
    db.execute("DELETE FROM mac_confiables WHERE mac=?", (mac,))
    db.commit(); db.close()
    # FIX rendimiento: ver comentario equivalente en api_agregar.
    actualizar_confiable_cache(mac, False)
    return jsonify({"success": True})

@app.route('/api/nombrar', methods=['POST'])
def api_nombrar():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    # FIX #4: validar MAC y limitar longitud del nombre
    mac    = request.json.get("mac", "").lower().strip()
    nombre = request.json.get("nombre", "").strip()[:64]
    if not mac_valida(mac):
        return jsonify({"success": False, "message": "MAC no válida"}), 400
    if not nombre:
        return jsonify({"success": False, "message": "Nombre vacío"}), 400
    guardar_nombre(mac, nombre)
    global CACHE_RESULTADO
    with _cache_lock:
        for d in CACHE_RESULTADO:
            if d["mac"] == mac:
                d["nombre"] = nombre
    return jsonify({"success": True, "mac": mac, "nombre": nombre})

@app.route('/api/puertos', methods=['POST'])
@limiter.limit("6 per minute")   # FIX: el nmap de esta ruta tarda hasta 20s, evita saturación
def api_puertos():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    ip = request.get_json().get("ip", "").strip()
    if not ip:
        return jsonify({"success": False, "message": "IP no proporcionada"})
    if not re.match(r"^\d{1,3}(\.\d{1,3}){3}$", ip):
        return jsonify({"success": False, "message": "IP no válida"})
    try:
        salida  = subprocess.check_output(
            ["nmap", "-T4", "-sT", "--top-ports", "100", "--open", "-n", ip], timeout=20
        ).decode()
        puertos = [
            {"puerto": p.split()[0], "servicio": p.split()[-1]}
            for p in salida.splitlines() if "/tcp" in p and "open" in p
        ]
        return jsonify({"success": True, "puertos": puertos})
    except subprocess.TimeoutExpired:
        return jsonify({"success": False, "message": "El escaneo tardó demasiado"})
    except Exception:
        logging.getLogger("accesos").warning("Error en escaneo de puertos para IP %s", ip)
        return jsonify({"success": False, "message": "Error al escanear puertos"})

# ── Historial ────────────────────────────────────────────────────────────────
@app.route('/api/historial')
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

@app.route('/api/historial/limpiar', methods=['POST'])
def api_historial_limpiar():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    db = get_db()
    db.execute("DELETE FROM historial_dispositivos")
    db.commit(); db.close()
    return jsonify({"success": True})

# ── Perfil ───────────────────────────────────────────────────────────────────
@app.route('/api/perfil', methods=['GET'])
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

@app.route('/api/perfil', methods=['POST'])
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

# ── Idioma de alertas ──────────────────────────────────────────────────────────
@app.route('/api/idioma', methods=['POST'])
def api_idioma_set():
    """Guarda el idioma que debe usarse para las alertas de Telegram.
    Se llama desde el frontend cada vez que el usuario cambia el idioma
    de la interfaz, para mantenerlos sincronizados."""
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    idioma = request.get_json().get("idioma", "es")
    if idioma not in ALERT_TEMPLATES:
        return jsonify({"success": False, "message": "Idioma no soportado"}), 400
    guardar_config("idioma_alertas", idioma)
    return jsonify({"success": True, "idioma": idioma})

# ── Configuración ─────────────────────────────────────────────────────────────
@app.route('/api/configuracion', methods=['GET'])
def api_config_get():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    token, chat = get_telegram_config()
    return jsonify({
        "telegram_token":      token,
        "telegram_chat_id":    chat,
        "intervalo_monitoreo": obtener_config("intervalo_monitoreo", str(CACHE_INTERVALO)),
        "session_timeout":     obtener_config("session_timeout", str(DEFAULT_SESSION)),
        "idioma_alertas":      get_idioma_alertas()
    })

@app.route('/api/configuracion', methods=['POST'])
def api_config_set():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    data = request.get_json()
    if "telegram_token" in data:
        guardar_config("telegram_token",   data["telegram_token"].strip())
    if "telegram_chat_id" in data:
        guardar_config("telegram_chat_id", data["telegram_chat_id"].strip())
    if "intervalo_monitoreo" in data:
        try:
            iv = max(30, int(data["intervalo_monitoreo"]))
            guardar_config("intervalo_monitoreo", iv)
            global _intervalo_actual
            _intervalo_actual = iv
        except Exception:
            return jsonify({"success": False, "message": "Intervalo inválido"})
    if "session_timeout" in data:
        try:
            st = max(300, int(data["session_timeout"]))
            guardar_config("session_timeout", st)
            app.permanent_session_lifetime = timedelta(seconds=st)
        except Exception:
            return jsonify({"success": False, "message": "Tiempo de sesión inválido"})
    if "idioma_alertas" in data:
        idioma = data["idioma_alertas"]
        if idioma in ALERT_TEMPLATES:
            guardar_config("idioma_alertas", idioma)
    return jsonify({"success": True})

@app.route('/api/telegram/test', methods=['POST'])
def api_telegram_test():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    token, chat = get_telegram_config()
    if not token or not chat:
        # FIX i18n: se devuelve una clave (message_key), no texto fijo en
        # español, para que el frontend la traduzca con t() según el
        # idioma activo del usuario.
        return jsonify({"success": False, "message_key": "cfgTelegramNotSet"})
    idioma = get_idioma_alertas()
    try:
        resp = requests.post(
            f"https://api.telegram.org/bot{token}/sendMessage",
            data={"chat_id": chat, "text": TEST_MESSAGES.get(idioma, TEST_MESSAGES["es"])},
            timeout=5
        )
        ok = resp.json().get("ok", False)
        return jsonify({
            "success": ok,
            "message_key": "cfgTelegramTestOk" if ok else "cfgTelegramTestFail"
        })
    except Exception:
        return jsonify({"success": False, "message_key": "cfgTelegramConnError"})

# ── Entry point ───────────────────────────────────────────────────────────────
if __name__ == '__main__':
    threading.Thread(target=escaneo_background, daemon=True).start()
    app.run(host='0.0.0.0', port=5555)
