// Tema, idioma, reloj y menús
// ── Modo oscuro ───────────────────────────────────────────────────────────
const root = document.documentElement;
const aplicarTema = () => {
  const dark = localStorage.getItem("modoOscuro") === "true";
  root.classList.toggle("dark", dark);
  actualizarIcono();
}
const actualizarIcono = () => {
  const dark = root.classList.contains("dark");
  $("icono-luna")?.classList.toggle("hidden", dark);
  $("icono-sol")?.classList.toggle("hidden", !dark);
  $("icono-luna-m")?.classList.toggle("hidden", dark);
  $("icono-sol-m")?.classList.toggle("hidden", !dark);
}
function toggleDarkMode() {
  localStorage.setItem("modoOscuro", root.classList.toggle("dark"));
  actualizarIcono();
}

async function setLang(lang) {
  await setLanguage(lang);
  const info = SUPPORTED_LANGS[lang];
  if (info) {
    const flag  = $("langFlag");
    const label = $("langLabel");
    if (flag)  flag.className    = `fi fi-${info.country} rounded-sm flex-shrink-0`;
    if (label) label.textContent = info.label;
  }
  $("langMenu")?.classList.add("hidden");

  // Persistir el idioma en el servidor para que las alertas de Telegram
  // (hilo en segundo plano, sin sesión) usen el mismo idioma que la UI.
  try {
    await postJSON("/api/idioma", { idioma: lang });
  } catch {
    // Silencioso: no bloqueamos el cambio de idioma en la UI.
  }
}

document.addEventListener("DOMContentLoaded", () => {
  // ── Idioma: sincronizar bandera/label con el idioma guardado ─────────────
  (() => {
    const lang = localStorage.getItem("lang") || "es";
    const info = SUPPORTED_LANGS[lang];
    if (!info) return;
    const flag  = $("langFlag");
    const label = $("langLabel");
    if (flag)  flag.className    = `fi fi-${info.country} rounded-sm flex-shrink-0`;
    if (label) label.textContent = info.label;
  })();

  aplicarTema();

  // ── Hora actual ───────────────────────────────────────────────────────────
  const actualizarHora = () => {
    const now    = new Date();
    const lang   = localStorage.getItem("lang") || "es";
    const locale = lang === "en" ? "en-US" : "es-CO";
    const timeEl = $("horaActual-time");
    const dateEl = $("horaActual-date");
    if (timeEl) timeEl.textContent = now.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: true });
    if (dateEl) dateEl.textContent = now.toLocaleDateString(locale, { weekday: "short", day: "2-digit", month: "short" });
  };
  setInterval(actualizarHora, 1000);
  actualizarHora();

  $("langBtn")?.addEventListener("click", () => $("langMenu")?.classList.toggle("hidden"));

  // ── Cerrar menús con click exterior ──────────────────────────────────────
  document.addEventListener("click", e => {
    ["langMenu", "trustMenu", "histEventoMenu"].forEach(id => {
      const menu = $(id);
      const btnMap = { langMenu: "langBtn", trustMenu: "trustBtn", histEventoMenu: "histEventoBtn" };
      const btn  = $(btnMap[id]);
      if (menu && btn && !menu.contains(e.target) && !btn.contains(e.target)) {
        menu.classList.add("hidden");
      }
    });
  });

  // ── Menú responsive ───────────────────────────────────────────────────────
  $("toggleMenu")?.addEventListener("click", () => {
    $("sidebar")?.classList.toggle("-translate-x-full");
    $("overlay")?.classList.toggle("hidden");
  });
  $("overlay")?.addEventListener("click", () => {
    $("sidebar")?.classList.add("-translate-x-full");
    $("overlay")?.classList.add("hidden");
  });
});
