"""Extensiones de Flask compartidas entre módulos."""
from flask_wtf.csrf import CSRFProtect
from flask_limiter import Limiter
from flask_limiter.util import get_remote_address

csrf = CSRFProtect()
limiter = Limiter(get_remote_address, default_limits=[], storage_uri="memory://")
oauth = None   # lo crea seguridad.py si OIDC está configurado
