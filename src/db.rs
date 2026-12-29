//! Base de datos SQLite (mismo esquema que la versión en Python).
use crate::config::{CACHE_INTERVALO, SESION_DEFECTO};
use rand::seq::{IndexedRandom, SliceRandom};
use rusqlite::{params, Connection, OptionalExtension, Result};
use std::{collections::HashSet, time::Duration};

pub const USUARIO_DEFECTO: &str = "lince@admin.com";

#[derive(Clone)]
pub struct Db {
    ruta: String,
}

pub struct Usuario {
    pub contrasena: String,
    pub nombre_display: String,
    pub debe_cambiar: bool,
}

const ESQUEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
CREATE TABLE IF NOT EXISTS usuarios (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario        TEXT UNIQUE NOT NULL,
    contrasena     TEXT NOT NULL,
    rol            TEXT NOT NULL,
    nombre_display TEXT DEFAULT '',
    auth_provider  TEXT NOT NULL DEFAULT 'local',
    debe_cambiar_credenciales INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS mac_confiables (mac TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS nombres_dispositivos (mac TEXT PRIMARY KEY, nombre TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS iconos_dispositivos (mac TEXT PRIMARY KEY, icono TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS primeras_detecciones (mac TEXT PRIMARY KEY, visto REAL NOT NULL);
CREATE TABLE IF NOT EXISTS vendor_cache (oui TEXT PRIMARY KEY, fabricante TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS detecciones_mac (
    mac TEXT PRIMARY KEY, count INTEGER NOT NULL,
    notificado INTEGER NOT NULL, ultima_vista REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS historial_dispositivos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    mac        TEXT    NOT NULL,
    ip         TEXT    NOT NULL,
    fabricante TEXT,
    confiable  INTEGER NOT NULL DEFAULT 0,
    nombre     TEXT,
    visto_en   REAL    NOT NULL,
    evento     TEXT    NOT NULL DEFAULT 'conectado'
);
CREATE TABLE IF NOT EXISTS configuracion (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
";

// Para bases creadas con versiones anteriores; fallan sin consecuencias si ya existen.
const MIGRACIONES: [&str; 4] = [
    "ALTER TABLE historial_dispositivos ADD COLUMN evento TEXT NOT NULL DEFAULT 'conectado'",
    "ALTER TABLE usuarios ADD COLUMN nombre_display TEXT DEFAULT ''",
    "ALTER TABLE usuarios ADD COLUMN auth_provider TEXT NOT NULL DEFAULT 'local'",
    "ALTER TABLE usuarios ADD COLUMN debe_cambiar_credenciales INTEGER NOT NULL DEFAULT 0",
];

const INDICES: &str = "
CREATE INDEX IF NOT EXISTS idx_historial_mac    ON historial_dispositivos(mac);
CREATE INDEX IF NOT EXISTS idx_historial_visto  ON historial_dispositivos(visto_en);
CREATE INDEX IF NOT EXISTS idx_historial_evento ON historial_dispositivos(evento);
";

fn password_aleatoria() -> String {
    const GRUPOS: [&[u8]; 4] = [
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        b"abcdefghijklmnopqrstuvwxyz",
        b"0123456789",
        b"!@#$%^&*().,?_-+=",
    ];
    let mut rng = rand::rng(); // generador criptográficamente seguro
    let todo = GRUPOS.concat();
    let mut clave: Vec<u8> = GRUPOS.iter().filter_map(|g| g.choose(&mut rng).copied()).collect();
    while clave.len() < 16 {
        clave.extend(todo.choose(&mut rng));
    }
    clave.shuffle(&mut rng);
    clave.into_iter().map(char::from).collect()
}

fn banner(usuario: &str, password: &str) {
    let linea = "═".repeat(64);
    println!(
        "{linea}\n  🦁 LINCE — 🇪🇸 Usuario admin creado / 🇬🇧 Admin user created / 🇫🇷 Admin créé\n{linea}\n   \
         username / usuario / utilisateur : {usuario}\n   \
         password / contraseña / mot de passe : {password}\n{linea}\n  \
         🇪🇸 Guardá esta contraseña ahora, no se vuelve a mostrar.\n     \
         Se te pedirá cambiarla en el primer inicio de sesión.\n  \
         🇬🇧 Save this password now, it will not be shown again.\n     \
         You'll be asked to change it on first login.\n  \
         🇫🇷 Enregistrez ce mot de passe maintenant, il ne sera plus affiché.\n     \
         On vous demandera de le changer à la première connexion.\n{linea}"
    );
}

impl Db {
    pub fn new(ruta: &str) -> Self {
        Self { ruta: ruta.into() }
    }

    pub fn conectar(&self) -> Result<Connection> {
        let c = Connection::open(&self.ruta)?;
        c.busy_timeout(Duration::from_secs(5))?;
        Ok(c)
    }

    /// Crea el esquema y, solo en una instalación nueva, el usuario admin.
    pub fn preparar(&self) -> Result<()> {
        if let Some(carpeta) = std::path::Path::new(&self.ruta).parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let c = self.conectar()?;
        c.execute_batch(ESQUEMA)?;
        for m in MIGRACIONES {
            let _ = c.execute(m, []);
        }
        c.execute_batch(INDICES)?;
        self.migrar_telegram()?;
        // Instalaciones anteriores: lo más antiguo que se sabe es lo que quede en el historial.
        c.execute(
            "INSERT OR IGNORE INTO primeras_detecciones(mac,visto) \
             SELECT mac, MIN(visto_en) FROM historial_dispositivos GROUP BY mac",
            [],
        )?;

        let total: i64 = c.query_row("SELECT COUNT(*) FROM usuarios", [], |r| r.get(0))?;
        if total == 0 {
            let password = password_aleatoria();
            let hash = bcrypt::hash(&password, 12)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            let creados = c.execute(
                "INSERT OR IGNORE INTO usuarios (usuario, contrasena, rol, debe_cambiar_credenciales) \
                 VALUES (?1, ?2, 'admin', 1)",
                params![USUARIO_DEFECTO, hash],
            )?;
            if creados == 1 {
                banner(USUARIO_DEFECTO, &password);
            }
        }
        Ok(())
    }

    // ── Usuarios ────────────────────────────────────────────────────────────
    pub fn usuario(&self, nombre: &str) -> Result<Option<Usuario>> {
        self.conectar()?
            .query_row(
                "SELECT contrasena, nombre_display, debe_cambiar_credenciales FROM usuarios WHERE usuario=?1",
                [nombre],
                |r| {
                    Ok(Usuario {
                        contrasena: r.get(0)?,
                        nombre_display: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                        debe_cambiar: r.get::<_, i64>(2)? != 0,
                    })
                },
            )
            .optional()
    }

    pub fn crear_usuario_sso(&self, email: &str, nombre: &str, hash: &str) -> Result<()> {
        self.conectar()?.execute(
            "INSERT INTO usuarios(usuario, contrasena, rol, nombre_display, auth_provider) \
             VALUES(?1,?2,'admin',?3,'sso')",
            params![email, hash, nombre],
        )?;
        Ok(())
    }

    pub fn guardar_nombre_display(&self, usuario: &str, nombre: &str) -> Result<()> {
        self.conectar()?.execute(
            "UPDATE usuarios SET nombre_display=?1 WHERE usuario=?2",
            params![nombre, usuario],
        )?;
        Ok(())
    }

    /// Cambia correo y/o contraseña y levanta la obligación de cambiarlas, todo o nada.
    pub fn cambiar_credenciales(&self, actual: &str, nuevo: &str, hash: Option<&str>) -> Result<()> {
        let mut c = self.conectar()?;
        let t = c.transaction()?;
        t.execute("UPDATE usuarios SET usuario=?1 WHERE usuario=?2", params![nuevo, actual])?;
        if let Some(h) = hash {
            t.execute("UPDATE usuarios SET contrasena=?1 WHERE usuario=?2", params![h, nuevo])?;
        }
        t.execute("UPDATE usuarios SET debe_cambiar_credenciales=0 WHERE usuario=?1", [nuevo])?;
        t.commit()
    }

    // ── Configuración ───────────────────────────────────────────────────────
    pub fn config(&self, clave: &str) -> Option<String> {
        self.conectar()
            .ok()?
            .query_row("SELECT valor FROM configuracion WHERE clave=?1", [clave], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn guardar_config(&self, clave: &str, valor: &str) -> Result<()> {
        self.conectar()?.execute(
            "INSERT INTO configuracion(clave,valor) VALUES(?1,?2) \
             ON CONFLICT(clave) DO UPDATE SET valor=excluded.valor",
            params![clave, valor],
        )?;
        Ok(())
    }

    fn config_numero(&self, clave: &str, defecto: u64) -> u64 {
        self.config(clave).and_then(|v| v.parse().ok()).unwrap_or(defecto)
    }

    pub fn session_timeout(&self) -> u64 {
        self.config_numero("session_timeout", SESION_DEFECTO)
    }

    pub fn intervalo(&self) -> u64 {
        self.config_numero("intervalo_monitoreo", CACHE_INTERVALO)
    }

    /// URL de Apprise, una por línea. La variable APPRISE_URLS manda sobre la base de datos,
    /// y las antiguas de Telegram siguen funcionando: se traducen a `tgram://`.
    pub fn apprise(&self) -> String {
        let env = |clave: &str| std::env::var(clave).ok().filter(|v| !v.is_empty());
        let mut urls: Vec<String> = match env("APPRISE_URLS") {
            // En una variable de entorno se separan con espacios.
            Some(v) => v.split_whitespace().map(String::from).collect(),
            None => self.config("apprise_urls").unwrap_or_default().lines().map(String::from).collect(),
        };
        if let (Some(token), Some(chat)) = (env("TELEGRAM_BOT_TOKEN"), env("TELEGRAM_CHAT_ID")) {
            let url = url_telegram(&token, &chat);
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
        urls.join("\n")
    }

    /// Pasa el Telegram guardado en la base de datos a la lista de Apprise, una sola vez.
    fn migrar_telegram(&self) -> Result<()> {
        let token = self.config("telegram_token").unwrap_or_default();
        let chat = self.config("telegram_chat_id").unwrap_or_default();
        if !token.trim().is_empty() && !chat.trim().is_empty() {
            let mut urls = self.config("apprise_urls").unwrap_or_default();
            if !urls.is_empty() {
                urls.push('\n');
            }
            urls.push_str(&url_telegram(token.trim(), chat.trim()));
            self.guardar_config("apprise_urls", &urls)?;
        }
        self.conectar()?
            .execute("DELETE FROM configuracion WHERE clave IN ('telegram_token','telegram_chat_id')", [])?;
        Ok(())
    }

    pub fn idioma_alertas(&self) -> String {
        self.config("idioma_alertas")
            .filter(|i| crate::config::idioma_valido(i))
            .unwrap_or_else(|| "es".into())
    }

    pub fn interfaces_elegidas(&self) -> Vec<String> {
        self.config("interfaces_escaneo")
            .unwrap_or_default()
            .split(',')
            .filter(|n| !n.is_empty())
            .map(String::from)
            .collect()
    }

    // ── Dispositivos ────────────────────────────────────────────────────────
    pub fn confiables(&self) -> Result<HashSet<String>> {
        let c = self.conectar()?;
        let mut q = c.prepare("SELECT mac FROM mac_confiables")?;
        let filas = q.query_map([], |r| r.get::<_, String>(0))?;
        filas.map(|m| m.map(|m| m.to_lowercase())).collect()
    }

    pub fn confiables_con_nombre(&self) -> Result<Vec<(String, Option<String>)>> {
        let c = self.conectar()?;
        let mut q = c.prepare(
            "SELECT c.mac, n.nombre FROM mac_confiables c \
             LEFT JOIN nombres_dispositivos n ON c.mac=n.mac ORDER BY c.mac",
        )?;
        let filas = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        filas.collect()
    }

    pub fn agregar_confiable(&self, mac: &str) -> Result<()> {
        let c = self.conectar()?;
        c.execute("INSERT OR IGNORE INTO mac_confiables(mac) VALUES(?1)", [mac])?;
        // Si luego se le quita la confianza, el conteo empieza de cero y puede volver a avisar.
        c.execute("DELETE FROM detecciones_mac WHERE mac=?1", [mac])?;
        Ok(())
    }

    pub fn eliminar_confiable(&self, mac: &str) -> Result<()> {
        self.conectar()?.execute("DELETE FROM mac_confiables WHERE mac=?1", [mac])?;
        Ok(())
    }

    pub fn nombre(&self, mac: &str) -> Option<String> {
        self.conectar()
            .ok()?
            .query_row("SELECT nombre FROM nombres_dispositivos WHERE mac=?1", [mac], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    /// Momento en que se vio el equipo por primera vez; si es nuevo, se anota `ahora`.
    pub fn visto_desde(&self, mac: &str, ahora: f64) -> Result<f64> {
        let c = self.conectar()?;
        c.execute("INSERT OR IGNORE INTO primeras_detecciones(mac,visto) VALUES(?1,?2)", rusqlite::params![mac, ahora])?;
        c.query_row("SELECT visto FROM primeras_detecciones WHERE mac=?1", [mac], |r| r.get(0))
    }

    pub fn icono(&self, mac: &str) -> Option<String> {
        self.conectar()
            .ok()?
            .query_row("SELECT icono FROM iconos_dispositivos WHERE mac=?1", [mac], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    /// Vacío = volver al icono automático.
    pub fn guardar_icono(&self, mac: &str, icono: &str) -> Result<()> {
        let c = self.conectar()?;
        if icono.is_empty() {
            c.execute("DELETE FROM iconos_dispositivos WHERE mac=?1", [mac])?;
        } else {
            c.execute(
                "INSERT INTO iconos_dispositivos(mac,icono) VALUES(?1,?2) \
                 ON CONFLICT(mac) DO UPDATE SET icono=excluded.icono",
                [mac, icono],
            )?;
        }
        Ok(())
    }

    pub fn guardar_nombre(&self, mac: &str, nombre: &str) -> Result<()> {
        self.conectar()?.execute(
            "INSERT INTO nombres_dispositivos(mac,nombre) VALUES(?1,?2) \
             ON CONFLICT(mac) DO UPDATE SET nombre=excluded.nombre",
            [mac, nombre],
        )?;
        Ok(())
    }

    pub fn fabricante(&self, oui: &str) -> Option<String> {
        self.conectar()
            .ok()?
            .query_row("SELECT fabricante FROM vendor_cache WHERE oui=?1", [oui], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn guardar_fabricante(&self, oui: &str, fabricante: &str) -> Result<()> {
        self.conectar()?.execute(
            "INSERT INTO vendor_cache(oui,fabricante) VALUES(?1,?2) \
             ON CONFLICT(oui) DO UPDATE SET fabricante=excluded.fabricante",
            [oui, fabricante],
        )?;
        Ok(())
    }

    /// (veces visto, ya notificado)
    pub fn deteccion(&self, mac: &str) -> Result<Option<(i64, bool)>> {
        self.conectar()?
            .query_row(
                "SELECT count, notificado FROM detecciones_mac WHERE mac=?1",
                [mac],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
    }

    pub fn guardar_deteccion(&self, mac: &str, veces: i64, notificado: bool, ultima: f64) -> Result<()> {
        self.conectar()?.execute(
            "INSERT INTO detecciones_mac(mac,count,notificado,ultima_vista) VALUES(?1,?2,?3,?4) \
             ON CONFLICT(mac) DO UPDATE SET count=excluded.count,\
             notificado=excluded.notificado,ultima_vista=excluded.ultima_vista",
            params![mac, veces, notificado, ultima],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn password_cumple_requisitos() {
        for _ in 0..50 {
            assert!(crate::seguridad::contrasena_segura(&password_aleatoria()));
        }
    }
}

fn url_telegram(token: &str, chat: &str) -> String {
    format!("tgram://{token}/{chat}")
}

#[cfg(test)]
mod pruebas_telegram {
    use super::*;

    #[test]
    fn el_telegram_guardado_pasa_a_apprise_una_vez() {
        let ruta = std::env::temp_dir().join(format!("lince-migra-{}.db", std::process::id()));
        let db = Db::new(ruta.to_str().unwrap());
        db.conectar().unwrap().execute_batch(ESQUEMA).unwrap();
        db.guardar_config("apprise_urls", "ntfy://a").unwrap();
        db.guardar_config("telegram_token", "1:abc").unwrap();
        db.guardar_config("telegram_chat_id", "-100").unwrap();
        db.migrar_telegram().unwrap();
        db.migrar_telegram().unwrap();
        assert_eq!(db.config("apprise_urls").unwrap(), "ntfy://a\ntgram://1:abc/-100");
        assert!(db.config("telegram_token").is_none());
        let _ = std::fs::remove_file(ruta);
    }
}

#[cfg(test)]
mod pruebas_visto {
    use super::*;

    #[test]
    fn la_primera_deteccion_no_cambia() {
        let ruta = std::env::temp_dir().join(format!("lince-visto-{}.db", std::process::id()));
        let db = Db::new(ruta.to_str().unwrap());
        db.conectar().unwrap().execute_batch(ESQUEMA).unwrap();
        assert_eq!(db.visto_desde("aa", 100.0).unwrap(), 100.0);
        assert_eq!(db.visto_desde("aa", 900.0).unwrap(), 100.0);
        let _ = std::fs::remove_file(ruta);
    }
}
