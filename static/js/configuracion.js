// ── Páginas de Configuración y Notificaciones ──────────────────────────────
// Cada página tiene solo sus campos; se carga y guarda lo que exista.
const campo = id => document.getElementById(id);

async function cargarConfig() {
  try {
    const data = await fetch("/api/configuracion").then(r => r.json());
    if (campo("apprise-lista")) {
      _servicios = (data.apprise_urls || "").split("\n").filter(Boolean);
      pintarServicios();
    }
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

// ── Notificaciones: cada servicio es una línea y se guarda al momento ──────
// null = aún no se han cargado; así no se pisa lo guardado con una lista vacía.
let _servicios = null;

function pintarServicios() {
  campo("apprise-lista").innerHTML = _servicios.map((url, i) => `
    <li>
      <span class="ap-tipo">${esc(url.split("://")[0])}</span>
      <span class="ap-url font-mono" title="${esc(url)}">${esc(url)}</span>
      <button type="button" class="ap-quitar" data-quitar="${i}" aria-label="${esc(t("appriseRemove"))}"><i data-lucide="trash-2"></i></button>
    </li>`).join("");
  campo("apprise-vacio").hidden = _servicios.length > 0;
  lucide.createIcons();
}

async function guardarServicios(lista) {
  if (!await enviarConfig({ apprise_urls: lista.join("\n") })) return false;
  _servicios = lista;
  pintarServicios();
  return true;
}

function prepararServicios() {
  campo("form-apprise")?.addEventListener("submit", async e => {
    e.preventDefault();
    const entrada = campo("apprise-nueva");
    const url = entrada.value.trim();
    if (!url || _servicios === null) return;
    if (!/^[^\s]+:\/\/[^\s]*$/.test(url) || _servicios.length >= 10) {
      return mostrarNotificacion(`✕ ${t("appriseInvalid")}`, "error");
    }
    if (await guardarServicios([..._servicios.filter(u => u !== url), url])) entrada.value = "";
  });
  campo("apprise-lista")?.addEventListener("click", e => {
    const boton = e.target.closest("[data-quitar]");
    if (boton) guardarServicios(_servicios.filter((_, i) => i !== Number(boton.dataset.quitar)));
  });
}

async function testApprise() {
  const res = await postJSON("/api/apprise/test", {}).catch(() => null);
  // El backend devuelve una clave (message_key) para traducir según el idioma activo.
  const texto = res?.message_key ? t(res.message_key) : t("cfgError");
  mostrarNotificacion(res?.success ? `✓ ${texto}` : `✕ ${texto}`, res?.success ? "success" : "error");
}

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
  prepararServicios();
  cargarConfig();
  cargarInterfaces();
});
