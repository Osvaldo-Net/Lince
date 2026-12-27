//! Inicio de sesión con SSO / OIDC (código de autorización con PKCE).
use crate::{
    config::OidcConfig, registro, seguridad::Cliente, sesion::token_aleatorio, sesion::Sesion, Estado,
};
use axum::{
    extract::{Extension, Query, State},
    response::{IntoResponse, Redirect, Response},
};
use openidconnect::{
    core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata, CoreUserInfoClaims},
    reqwest, AccessTokenHash, AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce,
    OAuth2TokenResponse, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use std::{collections::HashMap, time::Duration};

pub struct Oidc {
    http: reqwest::Client,
}

impl Oidc {
    pub fn new(_: &OidcConfig) -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self { http }
    }
}

struct Identidad {
    email: String,
    nombre: String,
}

fn error_login() -> Response {
    Redirect::to("/login?error=1").into_response()
}

fn url_retorno(app: &Estado, cliente: &Cliente) -> String {
    // PUBLIC_URL es más fiable que deducirlo de las cabeceras del proxy.
    if !app.config.public_url.is_empty() {
        return format!("{}/login/sso/callback", app.config.public_url);
    }
    let esquema = if cliente.https { "https" } else { "http" };
    format!("{esquema}://{}/login/sso/callback", cliente.host)
}

/// El issuer debe coincidir exactamente; se prueba sin y con barra final.
async fn descubrir(cfg: &OidcConfig, http: &reqwest::Client) -> Result<CoreProviderMetadata, String> {
    let mut fallo = String::new();
    for issuer in [cfg.issuer.clone(), format!("{}/", cfg.issuer)] {
        let url = IssuerUrl::new(issuer).map_err(|e| e.to_string())?;
        match CoreProviderMetadata::discover_async(url, http).await {
            Ok(m) => return Ok(m),
            Err(e) => fallo = format!("{e:?}"),
        }
    }
    Err(fallo)
}

pub async fn iniciar(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
) -> Response {
    let (Some(cfg), Some(oidc)) = (&app.config.oidc, &app.oidc) else {
        return Redirect::to("/login").into_response();
    };
    let preparar = async {
        let metadatos = descubrir(cfg, &oidc.http).await?;
        let cliente = CoreClient::from_provider_metadata(
            metadatos,
            ClientId::new(cfg.client_id.clone()),
            Some(ClientSecret::new(cfg.client_secret.clone())),
        )
        .set_redirect_uri(RedirectUrl::new(url_retorno(&app, &c)).map_err(|e| e.to_string())?);
        let (reto, verificador) = PkceCodeChallenge::new_random_sha256();
        let (state, nonce) = (token_aleatorio(), token_aleatorio());
        let (s_csrf, s_nonce) = (state.clone(), nonce.clone());
        let (url, _, _) = cliente
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                move || CsrfToken::new(s_csrf),
                move || Nonce::new(s_nonce),
            )
            .add_scope(Scope::new("email".into()))
            .add_scope(Scope::new("profile".into()))
            .set_pkce_challenge(reto)
            .url();
        s.datos().oidc = Some((state, nonce, verificador.secret().clone()));
        Ok::<_, String>(url.to_string())
    };
    match preparar.await {
        Ok(url) => Redirect::to(&url).into_response(),
        Err(e) => {
            registro::error(&format!("SSO: fallo al iniciar el flujo OIDC: {e}"));
            error_login()
        }
    }
}

/// Canjea el código, valida el ID token y obtiene correo y nombre.
async fn identificar(
    app: &Estado,
    cliente_http: &Cliente,
    codigo: String,
    nonce: String,
    verificador: String,
) -> Result<Identidad, String> {
    let (Some(cfg), Some(oidc)) = (&app.config.oidc, &app.oidc) else {
        return Err("SSO no configurado".into());
    };
    let metadatos = descubrir(cfg, &oidc.http).await?;
    let cliente = CoreClient::from_provider_metadata(
        metadatos,
        ClientId::new(cfg.client_id.clone()),
        Some(ClientSecret::new(cfg.client_secret.clone())),
    )
    .set_redirect_uri(RedirectUrl::new(url_retorno(app, cliente_http)).map_err(|e| e.to_string())?);

    let token = cliente
        .exchange_code(AuthorizationCode::new(codigo))
        .map_err(|e| e.to_string())?
        .set_pkce_verifier(PkceCodeVerifier::new(verificador))
        .request_async(&oidc.http)
        .await
        .map_err(|e| format!("token: {e:?}"))?;

    let id_token = token.id_token().ok_or("el proveedor no devolvió ID token")?;
    let comprobador = cliente.id_token_verifier();
    let claims = id_token
        .claims(&comprobador, &Nonce::new(nonce))
        .map_err(|e| format!("ID token no válido: {e}"))?;
    if let Some(esperado) = claims.access_token_hash() {
        let algoritmo = id_token.signing_alg().map_err(|e| e.to_string())?;
        let clave = id_token.signing_key(&comprobador).map_err(|e| e.to_string())?;
        let real = AccessTokenHash::from_token(token.access_token(), algoritmo, clave)
            .map_err(|e| e.to_string())?;
        if real != *esperado {
            return Err("el access token no corresponde al ID token".into());
        }
    }

    let mut email = claims.email().map(|e| e.to_string()).unwrap_or_default();
    let mut nombre = claims
        .name()
        .and_then(|n| n.get(None))
        .map(|n| n.to_string())
        .or_else(|| claims.given_name().and_then(|n| n.get(None)).map(|n| n.to_string()))
        .unwrap_or_default();

    // Algunos proveedores (Authelia) solo dan correo y nombre en /userinfo.
    if email.is_empty() || nombre.is_empty() {
        let pedido = cliente.user_info(token.access_token().clone(), Some(claims.subject().clone()));
        if let Ok(pedido) = pedido {
            match pedido.request_async::<openidconnect::EmptyAdditionalClaims, _, openidconnect::core::CoreGenderClaim>(&oidc.http).await {
                Ok(info) => {
                    let info: CoreUserInfoClaims = info;
                    if email.is_empty() {
                        email = info.email().map(|e| e.to_string()).unwrap_or_default();
                    }
                    if nombre.is_empty() {
                        nombre = info
                            .name()
                            .and_then(|n| n.get(None))
                            .map(|n| n.to_string())
                            .unwrap_or_default();
                    }
                }
                Err(e) => registro::aviso(&format!("SSO: userinfo no disponible: {e}")),
            }
        }
    }
    Ok(Identidad { email: email.trim().to_lowercase(), nombre })
}

pub async fn retorno(
    State(app): State<Estado>,
    Extension(s): Extension<Sesion>,
    Extension(c): Extension<Cliente>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let Some(cfg) = &app.config.oidc else {
        return Redirect::to("/login").into_response();
    };
    // Los datos del flujo son de un solo uso.
    let flujo = s.datos().oidc.take();
    let (Some((state, nonce, verificador)), Some(codigo)) = (flujo, q.get("code")) else {
        registro::error("SSO: retorno sin flujo iniciado o sin código");
        return error_login();
    };
    if q.get("state") != Some(&state) {
        registro::error("SSO: el parámetro state no coincide");
        return error_login();
    }
    let identidad = match identificar(&app, &c, codigo.clone(), nonce, verificador).await {
        Ok(i) => i,
        Err(e) => {
            registro::error(&format!("SSO: fallo en callback: {e}"));
            return error_login();
        }
    };
    let email = identidad.email;
    if email.is_empty() {
        registro::info("SSO: el proveedor no devolvió email (revisa los scopes/claims)");
        return error_login();
    }
    if !cfg.correos.is_empty() && !cfg.correos.contains(&email) {
        registro::info(&format!("SSO: correo no autorizado: {email}"));
        return error_login();
    }

    let existe = match app.db.usuario(&email) {
        Ok(u) => u.is_some(),
        Err(e) => {
            registro::error(&format!("SSO: error consultando usuario {email}: {e}"));
            return error_login();
        }
    };
    let guardado = if existe {
        // Se sincroniza en cada login, solo si el proveedor mandó un nombre.
        if identidad.nombre.is_empty() {
            Ok(())
        } else {
            app.db.guardar_nombre_display(&email, &identidad.nombre).map_err(|e| e.to_string())
        }
    } else if !cfg.auto_crear {
        registro::info(&format!("SSO: intento de login para {email} sin cuenta local (auto-create desactivado)"));
        return error_login();
    } else {
        // Contraseña aleatoria e inutilizable: esta cuenta solo entra por SSO.
        match super::acceso::hashear(token_aleatorio()).await {
            Ok(hash) => app
                .db
                .crear_usuario_sso(&email, &identidad.nombre, &hash)
                .map(|()| registro::info(&format!("SSO: usuario nuevo creado automáticamente: {email}")))
                .map_err(|e| e.to_string()),
            Err(_) => Err("no se pudo generar el hash".into()),
        }
    };
    if let Err(e) = guardado {
        registro::error(&format!("SSO: error creando usuario {email}: {e}"));
        return error_login();
    }

    s.iniciar(email.clone(), "sso");
    registro::info(&format!("Login SSO exitoso: {email}"));
    Redirect::to("/").into_response()
}
