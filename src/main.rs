//! Lince: monitorización de la red local.
mod apprise;
mod avisos;
mod config;
mod db;
mod escaner;
mod historial;
mod limite;
mod red;
mod registro;
mod rutas;
mod seguridad;
mod sesion;
mod telegram;
mod vistas;

use std::{net::SocketAddr, sync::Arc};

pub struct App {
    pub config: config::Config,
    pub db: db::Db,
    pub vistas: minijinja::Environment<'static>,
    pub escaner: escaner::Escaner,
    pub limites: limite::Limites,
    pub clave_cookies: axum_extra::extract::cookie::Key,
    pub http: reqwest::Client,
    pub oidc: Option<rutas::sso::Oidc>,
}

pub type Estado = Arc<App>;

#[tokio::main]
async fn main() {
    let config = config::Config::del_entorno().unwrap_or_else(|e| salir(&e));
    let db = db::Db::new("data/lan_guard.db");
    if let Err(e) = registro::iniciar("data/accesos.log") {
        salir(&format!("No se pudo abrir data/accesos.log: {e}"));
    }
    config.avisar();
    if let Err(e) = db.preparar() {
        salir(&format!("No se pudo preparar la base de datos: {e}"));
    }

    let puerto: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5555);
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_else(|e| salir(&format!("Cliente HTTP: {e}")));
    let estado: Estado = Arc::new(App {
        clave_cookies: sesion::derivar_clave(&config.secret_key),
        oidc: config.oidc.as_ref().map(rutas::sso::Oidc::new),
        vistas: vistas::crear("templates"),
        escaner: escaner::Escaner::default(),
        limites: limite::Limites::default(),
        config,
        db,
        http,
    });

    tokio::spawn(escaner::en_segundo_plano(estado.clone()));

    let servicio = rutas::crear(estado).into_make_service_with_connect_info::<SocketAddr>();
    let oyente = tokio::net::TcpListener::bind(("0.0.0.0", puerto))
        .await
        .unwrap_or_else(|e| salir(&format!("No se pudo abrir el puerto {puerto}: {e}")));
    registro::info(&format!("Lince escuchando en el puerto {puerto}"));
    if let Err(e) = axum::serve(oyente, servicio).with_graceful_shutdown(apagado()).await {
        salir(&format!("Error del servidor: {e}"));
    }
}

/// Docker detiene con SIGTERM; como PID 1 hay que atenderlo explícitamente.
async fn apagado() {
    use tokio::signal::unix::{signal, SignalKind};
    let mut term = signal(SignalKind::terminate()).expect("señal SIGTERM");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

fn salir(mensaje: &str) -> ! {
    eprintln!("{mensaje}");
    std::process::exit(1);
}
