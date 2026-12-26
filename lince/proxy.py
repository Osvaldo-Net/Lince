"""Soporte para proxy inverso."""
import ipaddress, os
from werkzeug.middleware.proxy_fix import ProxyFix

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
