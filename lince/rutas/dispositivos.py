"""Escaneo, confianza, nombres y puertos."""
from flask import Blueprint, jsonify, request, session
import logging, re, subprocess
from db import get_db
from .. import escaner
from ..datos import eliminar_deteccion, guardar_nombre, mac_valida, obtener_nombre
from ..extensiones import limiter

bp = Blueprint("dispositivos", __name__)

@bp.route('/api/scan')
@limiter.limit("60 per minute")   # FIX: límite generoso, solo lee la caché en memoria
def api_scan():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    return jsonify(escaner.leer_cache())

@bp.route('/api/scan', methods=['POST'])
@limiter.limit("6 per minute")   # lanza nmap, puede tardar
def api_scan_ahora():
    if 'usuario' not in session:
        return jsonify({"error": "No autorizado"}), 401
    if not escaner.actualizar_cache():
        return jsonify({"error": "No se pudo escanear la red"}), 502
    return jsonify(escaner.leer_cache())

# ── API MACs ─────────────────────────────────────────────────────────────────
@bp.route('/api/agregar', methods=['POST'])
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
    escaner.actualizar_confiable_cache(mac, True)
    # FIX: limpiar detección previa para que, si en el futuro se quita la
    # confianza a este MAC, el conteo empiece de cero y sí pueda notificar
    # de nuevo (antes quedaba con notificado=True para siempre).
    eliminar_deteccion(mac)
    return jsonify({"success": True, "nombre": obtener_nombre(mac)})

@bp.route('/api/eliminar', methods=['POST'])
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
    escaner.actualizar_confiable_cache(mac, False)
    return jsonify({"success": True})

@bp.route('/api/nombrar', methods=['POST'])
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
    escaner.renombrar_en_cache(mac, nombre)
    return jsonify({"success": True, "mac": mac, "nombre": nombre})

@bp.route('/api/puertos', methods=['POST'])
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
