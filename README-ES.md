<div align="center">

<img src="https://github.com/user-attachments/assets/3b5df5b6-2de6-4363-974f-f0ed2b23b499" width="120" alt="Lince logo" />

# Lince

**Monitorización de red y seguridad autoalojada, desde tu propio servidor.**

[![Docker](https://img.shields.io/badge/docker-netosvaltools%2Flince-0ea5e9?style=flat-square&logo=docker&logoColor=white&labelColor=0f172a)](https://hub.docker.com/r/netosvaltools/Lince)
[![Docker Pulls](https://img.shields.io/docker/pulls/netosvaltools/lince?style=flat-square&color=0ea5e9&labelColor=0f172a)](https://hub.docker.com/r/netosvaltools/Lince)
[![Languages](https://img.shields.io/badge/languages-ES%20%7C%20EN%20%7C%20FR-10b981?style=flat-square&labelColor=0f172a)](#)
[![Version](https://img.shields.io/github/v/release/Osvaldo-Net/Lince?style=flat-square&color=6366f1&labelColor=0f172a&label=version)](https://github.com/Osvaldo-Net/Lince/releases)

**Do you speak English?** Read the full documentation [here](https://github.com/Osvaldo-Net/Lince/blob/main/README.md).

</div>

---

> [!CAUTION]
> **Lince NUNCA debe exponerse a internet.** Está pensado solo para tu red local: no abras puertos en el router
> ni lo publiques con un proxy o túnel accesible desde fuera.

> [!NOTE]
> **Proyecto con fines de aprendizaje.** El backend, antes en Python, se ha reescrito en **Rust con ayuda de IA**.
>
> Las imágenes publicadas actualmente en Docker Hub son **las anteriores, con backend en Python**. Pronto se publicará
> una imagen de la versión en Rust para que puedas probarla. Mientras tanto, puedes construirla desde el código:
> `docker compose -f docker-compose-dev.yml up -d --build`

## ¿Qué es Lince?

Lince es una aplicación web autoalojada para el **escaneo y monitorización avanzada de tu red local**. Combina **Nmap** y **ARP** para identificar cada dispositivo conectado, clasificarlo como confiable o no confiable, y alertarte al instante con **Apprise** (Telegram, Discord, correo y más) si algo sospechoso aparece.

No requiere configuración manual de interfaz de red: Lince **detecta automáticamente** el segmento de red en el que se ejecuta. Todos los datos se almacenan localmente con **SQLite**, sin dependencias en la nube.

---

## Capturas de pantalla

**Panel principal**



![Dashboard](https://github.com/user-attachments/assets/4388d251-2c0a-45cc-9ece-6279a19578ba)



**Escaneo**

![Scanning](https://github.com/user-attachments/assets/cbcbe910-30a1-4273-8280-1140c4f64914)



**Historial**


![History](https://github.com/user-attachments/assets/3fae366d-82a3-4815-800b-e6d9724ea5af)


**Modo oscuro**


![Dark mode](https://github.com/user-attachments/assets/9f894cf2-5b3d-42c3-b944-36d12d3ec783)


---

## Funcionalidades

| Categoría | Detalles |
|---|---|
| **Escaneo** | Detecta automáticamente el segmento de red, Nmap + ARP, intervalo de escaneo configurable |
| **Panel principal** | Tarjetas de estadísticas (total / confiables / no confiables) con contadores animados en vivo |
| **Dispositivos** | Nombres personalizados, búsqueda de fabricante, escaneo de puertos por dispositivo |
| **Gestión de confianza** | Marcar/desmarcar dispositivos como confiables directamente desde la tabla o el panel lateral |
| **Historial** | Registro completo de conexión/desconexión con actualización automática y filtro por MAC |
| **Alertas** | Notificaciones en tiempo real con Apprise (Telegram, Discord, ntfy, correo…) para dispositivos no confiables, enviadas en el idioma seleccionado en la interfaz |
| **Autenticación** | Inicio de sesión local o SSO vía OIDC (ver más abajo) |
| **Perfil** | Cambio de nombre visible, correo y contraseña desde el panel lateral de perfil |
| **Interfaz** | Modo oscuro, cambio de idioma ES/EN/FR, barra lateral adaptable, paneles deslizantes |
| **Almacenamiento** | SQLite ligero, no necesita base de datos externa |

---

## Requisitos

- Docker y Docker Compose
- Un **proxy inverso con HTTPS** (Nginx, Caddy, Traefik, Zoraxy, etc.). Obligatorio con las imágenes publicadas y recomendado con la versión en Rust: consulta [Primer acceso](#primer-acceso).

---

## Instalación

### 1. Configurar variables de entorno

Crea un archivo `.env` en el mismo directorio:
```env
SECRET_KEY=tu_clave_segura_aqui
PUBLIC_URL=https://lince.example.com

# Opcional: si no quieres usar la etiqueta latest, define la versión a usar
# LINCE_VERSION=v4.0.x
```

Genera una clave segura con:
```bash
openssl rand -hex 32
```

### 2. Desplegar con Docker Compose
```yaml
services:
  Lince:
    container_name: Lince
    image: netosvaltools/lince:latest
    #image: netosvaltools/lince:${LINCE_VERSION:-v4.0.x}
    environment:
      SECRET_KEY: ${SECRET_KEY}
      PUBLIC_URL: ${PUBLIC_URL}
      TRUSTED_PROXIES: ${TRUSTED_PROXIES}
      OIDC_ALLOWED_EMAILS: ${OIDC_ALLOWED_EMAILS}
    volumes:
      - /etc/localtime:/etc/localtime:ro
      - ./data:/app/data
    network_mode: "host"
    cap_add:
      - NET_RAW
      - NET_ADMIN
    restart: unless-stopped
```
```bash
docker compose up -d
```

> ⚠️ `network_mode: host` es necesario para el escaneo de la LAN. Cambia `SECRET_KEY` antes de pasar a producción.

---

## Primer acceso

Lince escucha en el puerto **5555**, y se recomienda **acceder por HTTPS a través de un proxy inverso** (Nginx, Caddy, Traefik, Zoraxy, etc.):

```
https://lince.example.com
```

> ⚠️ **Con las imágenes publicadas (backend en Python) es obligatorio un proxy inverso con HTTPS**, porque la cookie de sesión siempre se marca como `Secure` y sobre `http://<IP-del-servidor>:5555` volverás al login en bucle. La versión en Rust solo la marca cuando entras por HTTPS, así que también funciona por HTTP dentro de tu red local (aunque HTTPS sigue siendo lo recomendable).
>
> Tu proxy inverso debe reenviar los encabezados `X-Forwarded-Proto` y `X-Forwarded-Host` (consulta el [ejemplo de Nginx](#ejemplo-de-proxy-inverso-nginx) más abajo).
>
> Si el proxy no está en el mismo host (o se conecta por la IP de la LAN), define `TRUSTED_PROXIES` con la IP desde la que llega, p. ej. `TRUSTED_PROXIES=192.168.1.10`.

**Configuración inicial: contraseña de administrador aleatoria:**

En el primer arranque (solo si aún no existen usuarios, ni locales ni de SSO), Lince crea automáticamente una cuenta de administrador con una contraseña generada aleatoriamente y la imprime **una sola vez** en los logs del contenedor:

```bash
docker compose logs -f
```

Verás algo como esto:

<img width="767" height="220" alt="image" src="https://github.com/user-attachments/assets/2ca91146-ec8c-445a-8e90-1b204c8208b9" />

| Campo | Valor |
|---|---|
| Usuario | `lince@admin.com` |
| Contraseña | *se muestra solo una vez en los logs en el primer arranque* |

> ⚠️ Copia esa contraseña de inmediato: no se vuelve a mostrar y no se puede recuperar desde la base de datos (se almacena como hash bcrypt, no en texto plano). Se te pedirá cambiarla en tu primer inicio de sesión.

---

## Páginas

Cada apartado tiene su propia página en el menú lateral:

- **Historial**: cronología de conexión/desconexión, filtrable por MAC y tipo de evento
- **Dispositivos confiables**: lista completa con edición de nombre en línea, añadir/eliminar sin recargar
- **Configuración**: interfaces de red a escanear, sesión, idioma y tema
- **Notificaciones**: alertas con Apprise
- **Perfil**: nombre visible y credenciales (correo + contraseña)

---

## Actualización
```bash
docker compose pull
docker compose up -d
```

---

## Variables de entorno

| Variable | Descripción | Obligatoria |
|---|---|---|
| `SECRET_KEY` | Clave secreta para el cifrado de sesión | ✅ Sí |
| `PUBLIC_URL` | URL pública HTTPS de tu instancia de Lince (p. ej. `https://lince.example.com`), usada para construir la URL de redirección correcta | Recomendada (obligatoria para SSO) |
| `TRUSTED_PROXIES` | IPs o redes (CIDR) de tu proxy inverso, separadas por comas. Solo de ellas se aceptan los encabezados `X-Forwarded-*`. Por defecto `127.0.0.1,::1` | Si el proxy está en otra IP |
| `OIDC_ISSUER` | URL de tu proveedor OIDC (issuer) | Solo para SSO |
| `OIDC_CLIENT_ID` | ID de cliente registrado con tu proveedor OIDC | Solo para SSO |
| `OIDC_CLIENT_SECRET` | Secreto de cliente registrado con tu proveedor OIDC | Solo para SSO |
| `OIDC_ALLOWED_EMAILS` | Correos autorizados a entrar por SSO, separados por comas. Vacío = cualquiera que tu proveedor autentique | Recomendada con SSO |
| `OIDC_AUTO_CREATE` | Crea automáticamente un usuario en el primer inicio de sesión SSO (`true`/`false`). Por defecto `true` si hay `OIDC_ALLOWED_EMAILS`, si no `false` | No |
| `DISABLE_LOCAL_LOGIN` | Deshabilita el inicio de sesión local (correo/contraseña), permite solo SSO (`true`/`false`) | No |

---

## Autenticación SSO vía OIDC

Lince soporta inicio de sesión único (SSO) a través de cualquier proveedor compatible con OIDC (Authelia, Keycloak, Authentik, etc.).

Por defecto, el inicio de sesión local permanece habilitado junto con OIDC, para que puedas usar ambos métodos a la vez. Establece `DISABLE_LOCAL_LOGIN=true` si quieres permitir únicamente el inicio de sesión por SSO.

### Ejemplo de configuración
```env
OIDC_ISSUER=https://auth.domain.com
OIDC_CLIENT_ID=lince
OIDC_CLIENT_SECRET=xxxxxxxxxxxx
PUBLIC_URL=https://lince.example.com
OIDC_AUTO_CREATE=true
DISABLE_LOCAL_LOGIN=false
```

> ⚠️ `PUBLIC_URL` es obligatoria para SSO: Lince la usa para construir correctamente la URL de redirección de OIDC.

### URL de redirección a registrar con tu proveedor
```
https://lince.example.com/login/sso/callback
```

### Ejemplo de configuración de cliente (Authelia)
```yaml
      - client_id: 'lince'
        client_name: 'Lince'
        client_secret: '$xxxxx'
        public: false
        authorization_policy: 'default_policy'
        claims_policy: 'lince_claims'
        consent_mode: 'pre-configured'
        pre_configured_consent_duration: 1w
        require_pkce: true
        pkce_challenge_method: 'S256'
        grant_types:
          - authorization_code
        response_types:
          - code
        scopes:
          - 'openid'
          - 'email'
          - 'profile'
        redirect_uris:
          - 'https://lince.example.com/login/sso/callback'
        token_endpoint_auth_method: 'client_secret_basic'
        access_token_signed_response_alg: 'none'
        userinfo_signed_response_alg: 'none'
      lince_claims:
        id_token:
          - 'email'
          - 'preferred_username'
          - 'profile'
          - 'name'
```

---

## Ejemplo de proxy inverso Nginx
```nginx
server {
    listen 443 ssl;
    server_name lince.example.com;

    ssl_certificate     /etc/ssl/certs/lince.example.com.crt;
    ssl_certificate_key /etc/ssl/private/lince.example.com.key;

    location / {
        proxy_pass http://192.168.1.50:5555;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-Host $host;
    }
}
```

---

## Solución de problemas

**Inicio sesión correctamente pero me devuelve a la página de login.**
Con las imágenes en Python, lo más probable es que estés accediendo a Lince por HTTP plano (`http://<IP-del-servidor>:5555`). La cookie de sesión está marcada como `Secure`, así que el navegador la descarta y cada petición parece no autenticada. Accede a Lince por HTTPS a través de un proxy inverso (consulta [Primer acceso](#primer-acceso)).

**La redirección de SSO va a una URL incorrecta o a `localhost`.**
Define `PUBLIC_URL` con la dirección HTTPS pública de tu instancia y asegúrate de que tu proxy inverso reenvíe los encabezados `X-Forwarded-Proto` y `X-Forwarded-Host`.

---

## Registro de accesos

El registro de accesos se almacena en:
```
/app/data/accesos.log
```

---

## Nota de seguridad

**Lince nunca debe exponerse directamente a internet, bajo ninguna circunstancia.** Está diseñado para funcionar únicamente dentro de tu red local. Si necesitas acceso remoto, usa una VPN como WireGuard, OpenVPN o Tailscale, o colócalo detrás de un proxy inverso autenticado en tu propia red privada; nunca abras su puerto directamente al internet público.

---

## Sobre este proyecto

> Los estilos van precompilados: si añades clases de Tailwind, ejecuta `sh tailwind/compilar.sh` (requiere Node).

Lince es un proyecto de afición, construido en mi tiempo libre por interés personal en redes, ciberseguridad y homelabs. Se desarrolla con ayuda de herramientas de IA, lo que agiliza el proceso y me permite experimentar más, pero cada función se prueba y se refina a mano antes de publicarse.

No hay ningún objetivo comercial detrás; solo la diversión de construir algo útil para mi propia red doméstica, y compartirlo por si también te resulta útil a ti.

---

## Notificaciones con Apprise

En **Notificaciones** escribe una URL de [Apprise](https://github.com/caronc/apprise/wiki) por línea (Discord, ntfy, correo, Slack…), o usa la variable `APPRISE_URLS` separándolas con espacios. Telegram se escribe `tgram://token_del_bot/id_del_chat`; si ya lo tenías configurado (o usas `TELEGRAM_BOT_TOKEN` y `TELEGRAM_CHAT_ID`) se convierte solo. La imagen en Rust ya trae `apprise`; si ejecutas Lince sin Docker, instálalo aparte.

## Iconos de dispositivos

Pulsa el icono de un equipo para elegir su tipo o su marca. Los logotipos vienen de [Simple Icons](https://simpleicons.org) y pertenecen a sus dueños; `scripts/marcas.mjs` regenera la lista.
