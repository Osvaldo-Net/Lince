"""Ajustes, idioma de alertas y prueba de Telegram."""
import threading
from flask import Blueprint, jsonify, request, session
import requests
from datetime import timedelta
from flask import current_app
from ..config import *
from ..datos import *
from ..escaner import actualizar_cache
from ..redes import interfaces_elegidas, listar_interfaces

bp = Blueprint("configuracion", __name__)

# ── Idioma de alertas ──────────────────────────────────────────────────────────
@bp.route('/api/idioma', methods=['POST'])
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

# ── Interfaces de red ─────────────────────────────────────────────────────────
@bp.route('/api/interfaces')
def api_interfaces():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    return jsonify({"disponibles": listar_interfaces(), "elegidas": interfaces_elegidas()})

# ── Configuración ─────────────────────────────────────────────────────────────
@bp.route('/api/configuracion', methods=['GET'])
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

@bp.route('/api/configuracion', methods=['POST'])
def api_config_set():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    data = request.get_json()
    if "interfaces" in data:
        pedidas = data["interfaces"]
        # Solo nombres que el sistema reporta: acaban como argumento de nmap.
        validas = {i["nombre"] for i in listar_interfaces()} | set(interfaces_elegidas())
        if not isinstance(pedidas, list) or not all(isinstance(n, str) and n in validas for n in pedidas):
            return jsonify({"success": False, "message": "Interfaz no válida"}), 400
        nuevas = ",".join(dict.fromkeys(pedidas))
        if nuevas != obtener_config("interfaces_escaneo", ""):
            guardar_config("interfaces_escaneo", nuevas)
            threading.Thread(target=actualizar_cache, daemon=True).start()
    if "telegram_token" in data:
        guardar_config("telegram_token",   data["telegram_token"].strip())
    if "telegram_chat_id" in data:
        guardar_config("telegram_chat_id", data["telegram_chat_id"].strip())
    if "intervalo_monitoreo" in data:
        try:
            iv = max(30, int(data["intervalo_monitoreo"]))
            guardar_config("intervalo_monitoreo", iv)
        except Exception:
            return jsonify({"success": False, "message": "Intervalo inválido"})
    if "session_timeout" in data:
        try:
            st = max(300, int(data["session_timeout"]))
            guardar_config("session_timeout", st)
            current_app.permanent_session_lifetime = timedelta(seconds=st)
        except Exception:
            return jsonify({"success": False, "message": "Tiempo de sesión inválido"})
    if "idioma_alertas" in data:
        idioma = data["idioma_alertas"]
        if idioma in ALERT_TEMPLATES:
            guardar_config("idioma_alertas", idioma)
    return jsonify({"success": True})

@bp.route('/api/telegram/test', methods=['POST'])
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
