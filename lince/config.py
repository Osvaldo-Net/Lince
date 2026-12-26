"""Configuración leída de las variables de entorno y constantes."""
import logging, os

CACHE_INTERVALO   = 120
HISTORIAL_DIAS    = 30
DEFAULT_SESSION   = 8 * 3600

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
