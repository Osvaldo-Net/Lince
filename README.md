<div align="center">

<img src="https://github.com/user-attachments/assets/3b5df5b6-2de6-4363-974f-f0ed2b23b499" width="120" alt="Lince logo" />

# Lince

**Network monitoring and security self-hosted, from your own server.**

[![Docker](https://img.shields.io/badge/docker-netosvaltools%2Flince-0ea5e9?style=flat-square&logo=docker&logoColor=white&labelColor=0f172a)](https://hub.docker.com/r/netosvaltools/Lince)
[![Docker Pulls](https://img.shields.io/docker/pulls/netosvaltools/lince?style=flat-square&color=0ea5e9&labelColor=0f172a)](https://hub.docker.com/r/netosvaltools/Lince)
[![Languages](https://img.shields.io/badge/languages-ES%20%7C%20EN%20%7C%20FR-10b981?style=flat-square&labelColor=0f172a)](#)
[![Version](https://img.shields.io/github/v/release/Osvaldo-Net/Lince?style=flat-square&color=6366f1&labelColor=0f172a&label=version)](https://github.com/Osvaldo-Net/Lince/releases)


**¿Hablas español?** Lee la documentación completa [aquí](https://github.com/Osvaldo-Net/Lince/blob/main/README-ES.md).

</div>

---

> [!CAUTION]
> **Lince must NEVER be exposed to the internet.** It is meant for your local network only: do not forward ports
> on your router or publish it through a proxy or tunnel reachable from outside.

> [!NOTE]
> **This is a learning project.** The backend, previously written in Python, has been rewritten in **Rust with the
> help of AI**.
>
> The images currently published on Docker Hub are **the previous ones, with the Python backend**. An image of the
> Rust version will be published soon so you can try it. Meanwhile, you can build it from source:
> `docker compose -f docker-compose-dev.yml up -d --build`

## What is Lince?

Lince is a self-hosted web application for **advanced scanning and monitoring of your local network**. It combines **Nmap** and **ARP** to identify every connected device, classify them as trusted or untrusted, and instantly alert you through **Apprise** (Telegram, Discord, email and more) if something suspicious shows up.

No manual network interface configuration required: Lince **auto-detects** the network segment it runs on. All data is stored locally with **SQLite**, no cloud dependencies.

---

## Screenshots

**Dashboard**

![Dashboard](https://github.com/user-attachments/assets/4388d251-2c0a-45cc-9ece-6279a19578ba)

**Scanning**

![Scanning](https://github.com/user-attachments/assets/cbcbe910-30a1-4273-8280-1140c4f64914)

**History**

![History](https://github.com/user-attachments/assets/3fae366d-82a3-4815-800b-e6d9724ea5af)

**Dark mode**

![Dark mode](https://github.com/user-attachments/assets/9f894cf2-5b3d-42c3-b944-36d12d3ec783)

---

## Features

| Category | Details |
|---|---|
| **Scanning** | Auto-detects network segment, Nmap + ARP, configurable scan interval |
| **Dashboard** | Stat cards (total / trusted / untrusted) with live animated counters |
| **Devices** | Custom names, manufacturer lookup, port scanning per device |
| **Trust management** | Mark/unmark devices as trusted directly from the table or the side panel |
| **History** | Full connection/disconnection log with auto-refresh and MAC filter |
| **Alerts** | Real-time Apprise notifications (Telegram, Discord, ntfy, email…) for untrusted devices, sent in the language selected in the UI |
| **Authentication** | Local login or SSO via OIDC (see below) |
| **Profile** | Display name, email and password change from the profile side panel |
| **UI** | Dark mode, ES/EN/FR language switch, responsive sidebar, slide-in panels |
| **Storage** | Lightweight SQLite, no external database needed |

---

## Requirements

- Docker and Docker Compose
- A **reverse proxy with HTTPS** (Nginx, Caddy, Traefik, Zoraxy, etc.). Required with the published images, recommended with the Rust version: see [First access](#first-access).

---

## Installation

### 1. Set environment variables

Create a `.env` file in the same directory:
```env
SECRET_KEY=your_secure_key_here
PUBLIC_URL=https://lince.example.com

# Optional: if you don't want to use the latest tag, set the version to use
# LINCE_VERSION=v4.0.x
```

Generate a secure key with:
```bash
openssl rand -hex 32
```

### 2. Deploy with Docker Compose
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

> ⚠️ `network_mode: host` is required for LAN scanning. Change `SECRET_KEY` before going to production.

---

## First access

Lince listens on port **5555**, and **accessing it over HTTPS through a reverse proxy** is recommended (Nginx, Caddy, Traefik, Zoraxy, etc.):

```
https://lince.example.com
```

> ⚠️ **With the published images (Python backend) an HTTPS reverse proxy is required**, because the session cookie is always marked `Secure` and over `http://<server-IP>:5555` you are sent back to the login page in a loop. The Rust version only marks it when you come in over HTTPS, so plain HTTP also works inside your local network (HTTPS is still recommended).
>
> Your reverse proxy must forward the `X-Forwarded-Proto` and `X-Forwarded-Host` headers (see the [Nginx example](#nginx-reverse-proxy-example) below).
>
> If the proxy is not on the same host (or connects through the LAN IP), set `TRUSTED_PROXIES` to the IP it connects from, e.g. `TRUSTED_PROXIES=192.168.1.10`.

**First-time setup: random admin password:**

On the very first startup (only if no users exist yet — no local or SSO accounts), Lince automatically creates an admin account with a randomly generated password and prints it **once** to the container logs:

```bash
docker compose logs -f
```

You'll see something like this:

<img width="767" height="220" alt="image" src="https://github.com/user-attachments/assets/a9ffa0d3-e5d7-4832-87f8-015707dc3fda" />

| Field | Value |
|---|---|
| Username | `lince@admin.com` |
| Password | *shown only once in the logs on first startup* |

> ⚠️ Copy that password right away: it is never shown again and can't be recovered from the database (it's stored as a bcrypt hash, not in plain text). You'll be required to change it on your first login.

---

## Pages

Each section has its own page in the sidebar:

- **History**: connection/disconnection timeline, filterable by MAC and event type
- **Trusted Devices**: full list with inline name editing, add/remove without reload
- **Settings**: network interfaces to scan, session, language and theme
- **Notifications**: Apprise alerts
- **Profile**: display name and credentials (email + password)

---

## Updating
```bash
docker compose pull
docker compose up -d
```

---

## Environment variables

| Variable | Description | Required |
|---|---|---|
| `SECRET_KEY` | Secret key for session encryption | ✅ Yes |
| `PUBLIC_URL` | Public HTTPS URL of your Lince instance (e.g. `https://lince.example.com`), used to build the correct redirect URL | Recommended (required for SSO) |
| `TRUSTED_PROXIES` | Comma-separated IPs or CIDR networks of your reverse proxy. `X-Forwarded-*` headers are only accepted from them. Default: `127.0.0.1,::1` | If the proxy uses another IP |
| `OIDC_ISSUER` | URL of your OIDC provider (issuer) | Only for SSO |
| `OIDC_CLIENT_ID` | Client ID registered with your OIDC provider | Only for SSO |
| `OIDC_CLIENT_SECRET` | Client secret registered with your OIDC provider | Only for SSO |
| `OIDC_ALLOWED_EMAILS` | Comma-separated emails allowed to sign in with SSO. Empty = anyone your identity provider authenticates | Recommended with SSO |
| `OIDC_AUTO_CREATE` | Create a user on first SSO login (`true`/`false`). Default: `true` if `OIDC_ALLOWED_EMAILS` is set, otherwise `false` | No |
| `DISABLE_LOCAL_LOGIN` | Disable local (email/password) login, only allow SSO (`true`/`false`) | No |

---

## SSO Authentication via OIDC

Lince supports Single Sign-On (SSO) through any OIDC-compliant provider (Authelia, Keycloak, Authentik, etc.).

By default, local login stays enabled alongside OIDC, so you can use both methods at the same time. Set `DISABLE_LOCAL_LOGIN=true` if you want to allow SSO login only.

### Example configuration
```env
OIDC_ISSUER=https://auth.domain.com
OIDC_CLIENT_ID=lince
OIDC_CLIENT_SECRET=xxxxxxxxxxxx
PUBLIC_URL=https://lince.example.com
OIDC_AUTO_CREATE=true
DISABLE_LOCAL_LOGIN=false
```

> ⚠️ `PUBLIC_URL` is required for SSO: Lince uses it to build the OIDC redirect URL correctly.

### Redirect URL to register with your provider
```
https://lince.example.com/login/sso/callback
```

### Example client config (Authelia)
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

## Nginx reverse proxy example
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

## Troubleshooting

**I log in successfully but I'm sent back to the login page.**
With the Python images, you are most likely accessing Lince over plain HTTP (`http://<server-IP>:5555`). The session cookie is marked `Secure`, so the browser discards it and every request looks unauthenticated. Access Lince over HTTPS through a reverse proxy (see [First access](#first-access)).

**The SSO redirect goes to the wrong URL or `localhost`.**
Set `PUBLIC_URL` to the public HTTPS address of your instance and make sure your reverse proxy forwards the `X-Forwarded-Proto` and `X-Forwarded-Host` headers.

---

## Access log

The access log is stored at:
```
/app/data/accesos.log
```

---

## Security note

**Lince must never be exposed directly to the internet, under any circumstances.** It is designed to run inside your local network only. If you need remote access, use a VPN such as WireGuard, OpenVPN, or Tailscale, or place it behind an authenticated reverse proxy on your own private network, never open its port directly to the public internet.

---

## About this project

> Styles are precompiled: if you add Tailwind classes, run `sh tailwind/compilar.sh` (needs Node).

Lince is a hobby project, built in my free time out of a personal interest in networking, cybersecurity, and homelabs. It's developed with the help of AI tools, which speeds up the process and lets me experiment more, but every feature is tested and refined by hand before release.

There's no commercial goal behind it, just the fun of building something useful for my own home network, and sharing it in case it's useful for yours too.

---

## Notifications with Apprise

Under **Notifications** enter one [Apprise](https://github.com/caronc/apprise/wiki) URL per line (Discord, ntfy, email, Slack…), or set `APPRISE_URLS` with the URLs separated by spaces. Telegram is `tgram://bot_token/chat_id`; an existing Telegram setup (or `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`) is converted automatically. The Rust image already ships `apprise`; if you run Lince without Docker, install it yourself.

## Device icons

Click a device icon to choose its type or brand. Logos come from [Simple Icons](https://simpleicons.org) and belong to their owners; `scripts/marcas.mjs` regenerates the list.
