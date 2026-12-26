"""Encabezados de seguridad (CSP) y cliente OIDC."""
import logging
from urllib.parse import urlparse
from flask_talisman import Talisman
from . import extensiones
from .config import *

def configurar_cabeceras(app):
    _form_action = "'self'"
    if OIDC_ENABLED:
        # El navegador hace un submit/redirect de nivel top-level hacia el IdP
        # durante el flujo OIDC; form-action debe permitirlo explícitamente.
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

def configurar_oidc(app):
    if OIDC_ENABLED:
        from authlib.integrations.flask_client import OAuth
        extensiones.oauth = OAuth(app)
        extensiones.oauth.register(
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
