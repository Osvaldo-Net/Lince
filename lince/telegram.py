"""Envío de alertas por Telegram."""
import logging, requests
from .config import ALERT_TEMPLATES
from .datos import get_telegram_config, get_idioma_alertas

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
