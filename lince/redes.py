"""Interfaces de red disponibles y cuáles se escanean."""
import ipaddress, json, logging, subprocess
from .datos import obtener_config

# Redes más grandes que /22 (1024 direcciones) se recortan para que nmap no expire.
PREFIJO_MINIMO = 22

def listar_interfaces():
    """Interfaces activas con IPv4, sin loopback ni los veth de Docker."""
    try:
        datos = json.loads(subprocess.check_output(["ip", "-j", "-4", "addr", "show", "up"]))
    except Exception as e:
        logging.getLogger("accesos").warning("No se pudieron listar las interfaces: %s", e)
        return []
    interfaces = []
    for d in datos:
        nombre = d.get("ifname", "")
        if nombre == "lo" or nombre.startswith("veth"):
            continue
        for a in d.get("addr_info", []):
            # Una dirección /32 (IP virtual, VPN) no tiene red que escanear
            if a.get("family") != "inet" or a["prefixlen"] >= 32:
                continue
            prefijo = max(a["prefixlen"], PREFIJO_MINIMO)
            red = ipaddress.ip_network(f"{a['local']}/{prefijo}", strict=False)
            interfaces.append({"nombre": nombre, "ip": a["local"], "red": str(red)})
    return interfaces

def interfaces_elegidas():
    return [n for n in obtener_config("interfaces_escaneo", "").split(",") if n]
