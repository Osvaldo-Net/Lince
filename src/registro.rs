//! Log de accesos, a consola y a archivo con rotación.
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
};

const MAXIMO: u64 = 5 * 1024 * 1024;
const COPIAS: u8 = 3;

struct Archivo {
    ruta: String,
    fichero: File,
}

static ARCHIVO: OnceLock<Mutex<Archivo>> = OnceLock::new();

fn abrir(ruta: &str) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(ruta)
}

pub fn iniciar(ruta: &str) -> std::io::Result<()> {
    if let Some(carpeta) = std::path::Path::new(ruta).parent() {
        fs::create_dir_all(carpeta)?;
    }
    let fichero = abrir(ruta)?;
    let _ = ARCHIVO.set(Mutex::new(Archivo { ruta: ruta.into(), fichero }));
    Ok(())
}

fn escribir(nivel: &str, mensaje: &str) {
    // Sin saltos de línea: parte del texto viene de lo que escribe el usuario.
    let mensaje = mensaje.replace(['\n', '\r'], " ");
    let linea = format!(
        "{} {nivel} [accesos] {mensaje}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S,%3f")
    );
    eprintln!("{linea}");
    let Some(archivo) = ARCHIVO.get() else { return };
    let Ok(mut a) = archivo.lock() else { return };
    if a.fichero.metadata().map(|m| m.len() > MAXIMO).unwrap_or(false) {
        for i in (1..COPIAS).rev() {
            let _ = fs::rename(format!("{}.{i}", a.ruta), format!("{}.{}", a.ruta, i + 1));
        }
        let _ = fs::rename(&a.ruta, format!("{}.1", a.ruta));
        if let Ok(nuevo) = abrir(&a.ruta) {
            a.fichero = nuevo;
        }
    }
    let _ = writeln!(a.fichero, "{linea}");
}

pub fn info(mensaje: &str) {
    escribir("INFO", mensaje);
}
pub fn aviso(mensaje: &str) {
    escribir("WARNING", mensaje);
}
pub fn error(mensaje: &str) {
    escribir("ERROR", mensaje);
}
