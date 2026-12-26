"""Registro de conexiones y desconexiones."""
from db import get_db
from .config import HISTORIAL_DIAS

_estado_anterior  = {}
_ausencias        = {}
ESCANEOS_PARA_DESCONECTAR = 2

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
