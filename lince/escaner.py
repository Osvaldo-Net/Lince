"""Escaneo de la red (nmap + ARP) y caché del último resultado."""
import logging, re, requests, socket, subprocess, threading, time
from .datos import *
from .historial import guardar_historial
from .redes import interfaces_elegidas, listar_interfaces
from .telegram import enviar_telegram

CACHE_RESULTADO   = []
_cache_lock       = threading.Lock()
_escaneo_lock     = threading.Lock()

# ── Fabricante ───────────────────────────────────────────────────────────────
def obtener_fabricante(mac):
    oui = mac.replace(":", "")[:6].upper()
    fab = obtener_vendor_cache(oui)
    if fab:
        return fab
    try:
        resp = requests.get(f"https://api.maclookup.app/v2/macs/{mac}", timeout=5)
        fab  = resp.json().get("company") or "Desconocido"
    except Exception:
        fab  = "Desconocido"
    if fab != "Desconocido":
        guardar_vendor_cache(oui, fab)
    return fab

# ── Escaneo ──────────────────────────────────────────────────────────────────
def obtener_red_local():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.connect(("8.8.8.8", 80))
        ip = s.getsockname()[0]
    return f"{ip}/24"

def redes_a_escanear():
    """Lista de (interfaz, red). Interfaz None = elección automática."""
    elegidas = interfaces_elegidas()
    if not elegidas:
        return [(None, obtener_red_local())]
    redes = [(i["nombre"], i["red"]) for i in listar_interfaces() if i["nombre"] in elegidas]
    faltan = set(elegidas) - {n for n, _ in redes}
    if faltan:
        logging.getLogger("accesos").warning("Interfaces no disponibles: %s", ", ".join(sorted(faltan)))
    return redes

def nmap_hosts(interfaz, red):
    """{ip: mac} de los equipos que responden, o None si nmap falló.

    La MAC sale de la propia respuesta ARP que recibe nmap: el kernel no la
    guarda en su tabla de vecinos si nunca habló con ese equipo, algo habitual
    en las interfaces secundarias. Queda en None si nmap no la informa."""
    comando = ["nmap", "-sn", "-PR", "-T3", "-n"] + (["-e", interfaz] if interfaz else []) + [red]
    try:
        salida = subprocess.check_output(comando, timeout=60).decode()
    except subprocess.TimeoutExpired:
        logging.getLogger("accesos").warning("nmap timeout escaneando %s", red)
        return None
    except Exception as e:
        logging.getLogger("accesos").error("Error en nmap: %s", str(e))
        return None
    hosts, ip = {}, None
    for linea in salida.splitlines():
        if linea.startswith("Nmap scan report for"):
            ip = linea.split()[-1]
            hosts[ip] = None
        elif linea.startswith("MAC Address:") and ip:
            hosts[ip] = linea.split()[2].lower()
    return hosts

def leer_arp():
    """Tabla de vecinos como {(interfaz, ip): mac}."""
    tabla = {}
    try:
        salida = subprocess.check_output(["ip", "neigh", "show"]).decode()
        for linea in salida.splitlines():
            if not any(s in linea.upper() for s in ["REACHABLE", "STALE", "DELAY", "PROBE", "PERMANENT"]):
                continue
            m = re.match(r"(\d+\.\d+\.\d+\.\d+)\s+dev\s+(\S+)\s+lladdr\s+([\da-f:]{17})", linea, re.I)
            if m:
                tabla[(m.group(2), m.group(1))] = m.group(3).lower()
    except Exception as e:
        logging.getLogger("accesos").warning("Error leyendo ARP: %s", str(e))
    return tabla

def escanear_red():
    ahora      = time.time()
    confiables = obtener_confiables()

    resultados = [(interfaz, nmap_hosts(interfaz, red)) for interfaz, red in redes_a_escanear()]
    if all(hosts is None for _, hosts in resultados):
        return None

    arp = leer_arp()
    por_ip = {ip: mac for (_, ip), mac in arp.items()}
    encontrados = {}   # mac -> ip; un equipo visible en dos interfaces cuenta una vez
    for interfaz, hosts in resultados:
        for ip, mac in (hosts or {}).items():
            mac = mac or (arp.get((interfaz, ip)) if interfaz else por_ip.get(ip))
            if mac:
                encontrados.setdefault(mac, ip)

    dispositivos = []
    for mac, ip in encontrados.items():
        fab       = obtener_fabricante(mac)
        confiable = mac in confiables
        nombre    = obtener_nombre(mac)
        dispositivos.append({"ip": ip, "mac": mac, "fabricante": fab, "confiable": confiable, "nombre": nombre})
        if not confiable:
            reg = obtener_deteccion(mac)
            if not reg:
                guardar_deteccion(mac, 1, False, ahora)
            else:
                count      = reg["count"] + 1
                notificado = reg["notificado"]
                guardar_deteccion(mac, count, notificado, ahora)
                if count >= 3 and not notificado:
                    if enviar_telegram(mac, ip, fab):
                        guardar_deteccion(mac, count, True, ahora)

    try:
        guardar_historial(dispositivos, ahora)
    except Exception as e:
        logging.getLogger("accesos").error("Error guardando historial: %s", str(e))
    return dispositivos

def actualizar_cache():
    """Escanea la red. Devuelve False si falló (se conserva el último resultado)."""
    global CACHE_RESULTADO
    with _escaneo_lock:   # evita dos escaneos a la vez (automático y manual)
        resultado = escanear_red()
        if resultado is None:
            return False
        with _cache_lock:
            CACHE_RESULTADO = resultado
    return True

def actualizar_confiable_cache(mac, confiable):
    """Actualiza solo el flag 'confiable' de un dispositivo ya presente en
    la caché en memoria, sin disparar un escaneo nmap completo de la red.
    Se usa en /api/agregar y /api/eliminar para responder al instante;
    el próximo ciclo del escaneo en segundo plano ya refresca todo lo demás."""
    with _cache_lock:
        for d in CACHE_RESULTADO:
            if d["mac"] == mac:
                d["confiable"] = confiable

def leer_cache():
    with _cache_lock:
        return list(CACHE_RESULTADO)

def renombrar_en_cache(mac, nombre):
    with _cache_lock:
        for d in CACHE_RESULTADO:
            if d["mac"] == mac:
                d["nombre"] = nombre

def escaneo_background():
    while True:
        try:
            actualizar_cache()
        except Exception as e:
            logging.getLogger("accesos").error("Error en escaneo background: %s", str(e))
        time.sleep(get_intervalo())
