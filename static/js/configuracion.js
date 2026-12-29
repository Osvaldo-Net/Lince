// ── Páginas de Configuración y Notificaciones ──────────────────────────────
// Cada página tiene solo sus campos; se carga y guarda lo que exista.
const campo = id => document.getElementById(id);

async function cargarConfig() {
  try {
    const data = await fetch("/api/configuracion").then(r => r.json());
    if (campo("cfg-token"))     campo("cfg-token").value     = data.telegram_token      || "";
    if (campo("cfg-chat"))      campo("cfg-chat").value      = data.telegram_chat_id    || "";
    if (campo("cfg-apprise"))   campo("cfg-apprise").value   = data.apprise_urls        || "";
    if (campo("cfg-intervalo")) campo("cfg-intervalo").value = data.intervalo_monitoreo || "120";
    if (campo("cfg-session"))   campo("cfg-session").value   = ((parseInt(data.session_timeout) || 28800) / 3600).toFixed(1);
  } catch {
    mostrarNotificacion(`✕ ${t("connectionError")}`, "error");
  }
}

// null = la lista no se pudo cargar y no debe guardarse
let _interfacesCargadas = false;

async function cargarInterfaces() {
  const cont = campo("cfg-interfaces");
  if (!cont) return;
  try {
    const data = await fetch("/api/interfaces").then(r => r.json());
    // Las elegidas que ya no existen se muestran para poder desmarcarlas
    const ausentes = data.elegidas
      .filter(n => !data.disponibles.some(i => i.nombre === n))
      .map(n => ({ nombre: n, ip: "", red: "" }));
    cont.innerHTML = [...data.disponibles, ...ausentes].map(i => `
      <label class="flex items-center gap-3 px-3.5 py-2.5 rounded-[10px] border border-slate-200/80 dark:border-slate-800/60 cursor-pointer">
        <input type="checkbox" value="${esc(i.nombre)}" ${data.elegidas.includes(i.nombre) ? "checked" : ""}>
        <span class="font-semibold text-solid">${esc(i.nombre)}</span>
        <span class="cfg-hint tabular-nums">${i.ip ? `${esc(i.ip)} · ${esc(i.red)}` : "—"}</span>
      </label>`).join("");
    _interfacesCargadas = true;
  } catch {
    cont.textContent = t("connectionError");
  }
}

async function enviarConfig(cambios) {
  try {
    const data = await postJSON("/api/configuracion", cambios);
    mostrarNotificacion(data.success ? `✓ ${t("cfgSaved")}` : `✕ ${t("cfgError")}`, data.success ? "success" : "error");
    return data.success;
  } catch {
    mostrarNotificacion(`✕ ${t("cfgError")}`, "error");
    return false;
  }
}

function guardarConfig() {
  const horas = parseFloat(campo("cfg-session").value) || 8;
  const cambios = {
    intervalo_monitoreo: parseInt(campo("cfg-intervalo").value) || 120,
    session_timeout: Math.max(300, Math.round(horas * 3600))
  };
  if (_interfacesCargadas) {
    cambios.interfaces = [...document.querySelectorAll("#cfg-interfaces input:checked")].map(c => c.value);
  }
  return enviarConfig(cambios);
}

const datosTelegram = () => ({
  telegram_token: campo("cfg-token").value.trim(),
  telegram_chat_id: campo("cfg-chat").value.trim()
});

const datosApprise = () => ({ apprise_urls: campo("cfg-apprise").value });

function guardarNotificaciones() { return enviarConfig({ ...datosTelegram(), ...datosApprise() }); }

// Guarda lo escrito y lanza la prueba del canal.
async function probarCanal(datos, url) {
  const guardado = await postJSON("/api/configuracion", datos).catch(() => null);
  if (!guardado?.success) return mostrarNotificacion(`✕ ${t("cfgError")}`, "error");
  const res = await postJSON(url, {}).catch(() => null);
  // El backend devuelve una clave (message_key) para traducir según el idioma activo.
  const texto = res?.message_key ? t(res.message_key) : t("cfgError");
  mostrarNotificacion(res?.success ? `✓ ${texto}` : `✕ ${texto}`, res?.success ? "success" : "error");
}

const testTelegram = () => probarCanal(datosTelegram().telegram_token ? datosTelegram() : {}, "/api/telegram/test");
const testApprise = () => probarCanal(datosApprise(), "/api/apprise/test");

function setIntervalo(val) { campo("cfg-intervalo").value = val; }

// ── Pestañas (la activa queda en la URL: /configuracion#apariencia) ────────
function mostrarPestana() {
  const tabs = [...document.querySelectorAll("[data-tab]")];
  if (!tabs.length) return;
  const pedida = location.hash.slice(1);
  const activa = tabs.some(b => b.dataset.tab === pedida) ? pedida : tabs[0].dataset.tab;
  tabs.forEach(b => b.setAttribute("aria-selected", b.dataset.tab === activa));
  document.querySelectorAll("[data-panel]").forEach(p => { p.hidden = p.dataset.panel !== activa; });
  // Idioma y tema se aplican al momento: no necesitan "Guardar"
  campo("cfg-acciones").hidden = activa === "apariencia";
}

document.addEventListener("DOMContentLoaded", () => {
  document.querySelectorAll("[data-tab]").forEach(b => b.addEventListener("click", () => {
    history.replaceState(null, "", `#${b.dataset.tab}`);
    mostrarPestana();
  }));
  window.addEventListener("hashchange", mostrarPestana);
  mostrarPestana();
  cargarConfig();
  cargarInterfaces();
});
