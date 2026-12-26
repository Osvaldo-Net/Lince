"""Punto de entrada: crea la app y arranca el escaneo en segundo plano."""
import threading

from lince import crear_app
from lince.escaner import escaneo_background

app = crear_app()

if __name__ == '__main__':
    threading.Thread(target=escaneo_background, daemon=True).start()
    app.run(host='0.0.0.0', port=5555)
