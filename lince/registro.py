"""Log de accesos, a archivo con rotación y a consola."""
import logging
from logging.handlers import RotatingFileHandler

# FIX #5: Log con rotación para evitar disco lleno
logger = logging.getLogger("accesos")

def configurar_log():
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
