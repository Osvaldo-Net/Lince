// ── Nombre / perfil ────────────────────────────────────────────────────────────
function _syncNombreUI(nombre) {
  const sn   = document.getElementById("sidebar-user-name");
  const disp = document.getElementById("perfil-nombre-display");
  if (sn)   sn.textContent   = nombre;
  if (disp) disp.textContent = nombre;
}

fetch("/api/perfil").then(r => r.json()).then(data => {
  if (data.nombre_display) _syncNombreUI(data.nombre_display);
}).catch(() => {});

// Mensajes inline de los formularios del perfil
function _mostrarMsg(el, ok, texto) {
  if (!el) return;
  el.textContent = texto;
  el.className   = `${ok ? "text-brand-600 dark:text-brand-400" : "text-rose-600 dark:text-rose-300"}`;
  el.style.fontSize = "13px";
  el.classList.remove("hidden");
}

function abrirPerfil() {
  abrirPanel("panel-perfil");
  fetch("/api/perfil").then(r => r.json()).then(data => {
    const inp = document.getElementById("cfg-display-name");
    if (inp) inp.value = data.nombre_display || "";
    _syncNombreUI(data.nombre_display || data.usuario);

    // Si la cuenta es SSO, ocultar nombre y credenciales locales y mostrar el aviso
    // (el backend también bloquea ambos endpoints, esto es solo la UI).
    const esSso    = data.auth_provider === "sso";
    const bqNombre = document.getElementById("perfil-nombre-local");
    const bqCreds  = document.getElementById("perfil-credenciales-local");
    const aviso    = document.getElementById("perfil-sso-notice");
    if (bqNombre) bqNombre.classList.toggle("hidden", esSso);
    if (bqCreds)  bqCreds.classList.toggle("hidden", esSso);
    if (aviso)    aviso.classList.toggle("hidden", !esSso);
  }).catch(() => {});
}

async function guardarNombrePerfil() {
  const nombre = document.getElementById("cfg-display-name").value.trim();
  const msg    = document.getElementById("cfg-name-msg");
  try {
    const data = await postJSON("/api/perfil", { nombre_display: nombre });
    _mostrarMsg(msg, data.success, data.success ? `✓ ${t("profileNameSaved")}` : `✕ ${t("cfgError")}`);
    if (data.success) {
      _syncNombreUI(nombre || document.getElementById("sidebar-user-name").textContent);
      setTimeout(() => msg.classList.add("hidden"), 3000);
    }
  } catch {
    _mostrarMsg(msg, false, `✕ ${t("cfgError")}`);
  }
}

// ── Credenciales ─────────────────────────────────────────────────────────────────
async function guardarCredenciales() {
  const actual  = document.getElementById("cfg-pass-actual").value;
  const email   = document.getElementById("cfg-new-email").value.trim();
  const newPass = document.getElementById("cfg-new-pass").value;
  const confirm = document.getElementById("cfg-confirm-pass").value;
  const msg     = document.getElementById("cfg-cred-msg");
  if (!actual) {
    _mostrarMsg(msg, false, t("cfgCurrentPass") + " requerida");
    return;
  }
  try {
    const data = await postJSON("/api/cambiar-credenciales", {
      contrasena_actual: actual, nuevo_usuario: email,
      nueva_contrasena: newPass, confirmar_contrasena: confirm
    });
    // Si el backend manda message_key (ej. bloqueo por SSO) se traduce con t();
    // si no, se usa el texto plano (message) como en los demás casos.
    const texto = data.message_key ? t(data.message_key) : (data.message || t("cfgCredError"));
    _mostrarMsg(msg, data.success, data.success ? `✓ ${t("cfgCredSaved")}` : `✕ ${texto}`);
    if (data.success) setTimeout(() => msg.classList.add("hidden"), 3000);
  } catch {
    _mostrarMsg(msg, false, `✕ ${t("cfgCredError")}`);
  }
}
