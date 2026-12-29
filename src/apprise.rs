//! Envío mediante la herramienta `apprise` (Discord, ntfy, correo, Slack y muchos más).
use std::{process::Stdio, time::Duration};
use tokio::process::Command;

pub const MAXIMO: usize = 10;

/// Una URL por línea. None si alguna no parece una URL de Apprise o hay demasiadas.
pub fn urls(texto: &str) -> Option<Vec<&str>> {
    let lista: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let valida = |u: &&str| u.contains("://") && u.len() <= 500 && !u.chars().any(char::is_whitespace);
    (lista.len() <= MAXIMO && lista.iter().all(valida)).then_some(lista)
}

pub enum Fallo {
    NoInstalado,
    Rechazado,
    Tiempo,
}

pub async fn enviar(urls: &[&str], texto: &str) -> Result<(), Fallo> {
    let hijo = Command::new("apprise")
        .args(["--title", "Lince", "--body", texto])
        // Por entorno y no como argumentos: las URL llevan claves y `ps` las mostraría.
        .env("APPRISE_URLS", urls.join(" "))
        .env_remove("SECRET_KEY")
        .env_remove("OIDC_CLIENT_SECRET")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    match tokio::time::timeout(Duration::from_secs(30), hijo).await {
        Err(_) => Err(Fallo::Tiempo),
        Ok(Err(_)) => Err(Fallo::NoInstalado),
        Ok(Ok(estado)) if estado.success() => Ok(()),
        Ok(Ok(_)) => Err(Fallo::Rechazado),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn valida_las_urls() {
        assert_eq!(urls("ntfy://tema\n\n discord://a/b ").unwrap().len(), 2);
        assert_eq!(urls("").unwrap().len(), 0);
        assert!(urls("sin-esquema").is_none());
        assert!(urls("ntfy://a --config=x").is_none());
        assert!(urls(&"a://b\n".repeat(MAXIMO + 1)).is_none());
    }
}
