// ── Configuración modal ──────────────────────────────────────────────────────────
async function abrirConfig() {
  document.getElementById("modal-config")?.classList.remove("hidden");
  try {
    const data = await fetch("/api/configuracion").then(r => r.json());
    document.getElementById("cfg-token").value     = data.telegram_token     || "";
    document.getElementById("cfg-chat").value      = data.telegram_chat_id   || "";
    document.getElementById("cfg-intervalo").value = data.intervalo_monitoreo || "120";
    document.getElementById("cfg-session").value   = ((parseInt(data.session_timeout) || 28800) / 3600).toFixed(1);
  } catch {}
  if (typeof lucide !== "undefined") lucide.createIcons();
}

function cerrarConfig() {
  document.getElementById("modal-config")?.classList.add("hidden");
}

async function guardarConfig() {
  const token     = document.getElementById("cfg-token").value.trim();
  const chat      = document.getElementById("cfg-chat").value.trim();
  const intervalo = parseInt(document.getElementById("cfg-intervalo").value) || 120;
  const sessionH  = parseFloat(document.getElementById("cfg-session").value) || 8;
  const sessionS  = Math.max(300, Math.round(sessionH * 3600));
  try {
    const data = await postJSON("/api/configuracion", {
      telegram_token: token, telegram_chat_id: chat,
      intervalo_monitoreo: intervalo, session_timeout: sessionS
    });
    mostrarNotificacion(data.success ? `✓ ${t("cfgSaved")}` : `✕ ${t("cfgError")}`, data.success ? "success" : "error");
    if (data.success) cerrarConfig();
  } catch { mostrarNotificacion(`✕ ${t("cfgError")}`, "error"); }
}

async function testTelegram() {
  const token = document.getElementById("cfg-token").value.trim();
  const chat  = document.getElementById("cfg-chat").value.trim();
  // Guardar primero si hay token nuevo, luego testear
  if (token) {
    await postJSON("/api/configuracion", { telegram_token: token, telegram_chat_id: chat }).catch(() => {});
  }
  const res = await postJSON("/api/telegram/test", {}).catch(() => null);
  // El backend devuelve una clave (message_key) para traducir según el idioma activo.
  const texto = res?.message_key ? t(res.message_key) : t("cfgError");
  mostrarNotificacion(
    res?.success ? `✓ ${texto}` : `✕ ${texto}`,
    res?.success ? "success" : "error"
  );
}

function setIntervalo(val) { document.getElementById("cfg-intervalo").value = val; }
