"""Acceso a la base de datos: configuración y dispositivos."""
import os, re
from db import get_db
from .config import *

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
    try:
        return int(obtener_config("intervalo_monitoreo", str(CACHE_INTERVALO)))
    except Exception:
        return CACHE_INTERVALO

def get_idioma_alertas():
    """Idioma usado para las alertas de Telegram. Se guarda por separado
    del idioma de la interfaz (que vive en localStorage del navegador),
    porque el hilo de escaneo en segundo plano no tiene acceso a eso."""
    idioma = obtener_config("idioma_alertas", "es")
    return idioma if idioma in ALERT_TEMPLATES else "es"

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

# ── Validación de MAC ────────────────────────────────────────────────────────
MAC_REGEX = re.compile(r"^([0-9a-f]{2}:){5}[0-9a-f]{2}$")

def mac_valida(mac: str) -> bool:
    return bool(MAC_REGEX.match(mac.lower()))
