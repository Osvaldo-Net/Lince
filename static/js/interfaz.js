// Tema, idioma, reloj y menús
// ── Modo oscuro ───────────────────────────────────────────────────────────
const root = document.documentElement;
const aplicarTema = () => {
  root.classList.toggle("dark", localStorage.getItem("modoOscuro") === "true");
  marcarOpciones();
}
// Resalta el idioma y el tema activos en Configuración → Apariencia
const marcarOpciones = () => {
  const lang = localStorage.getItem("lang") || "es";
  const dark = String(root.classList.contains("dark"));
  document.querySelectorAll("[data-lang]").forEach(b => b.setAttribute("aria-pressed", b.dataset.lang === lang));
  document.querySelectorAll("[data-tema]").forEach(b => b.setAttribute("aria-pressed", b.dataset.tema === dark));
}
function fijarTema(oscuro) {
  localStorage.setItem("modoOscuro", oscuro);
  aplicarTema();
}

async function setLang(lang) {
  await setLanguage(lang);
  marcarOpciones();

  // Persistir el idioma en el servidor para que las alertas de Telegram
  // (hilo en segundo plano, sin sesión) usen el mismo idioma que la UI.
  try {
    await postJSON("/api/idioma", { idioma: lang });
  } catch {
    // Silencioso: no bloqueamos el cambio de idioma en la UI.
  }
}

// ── Hora actual ───────────────────────────────────────────────────────────
const actualizarHora = () => {
  const now    = new Date();
  const lang   = localStorage.getItem("lang") || "es";
  const locale = lang === "en" ? "en-US" : "es-CO";
  const timeEl = document.getElementById("horaActual-time");
  const dateEl = document.getElementById("horaActual-date");
  if (timeEl) timeEl.textContent = now.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: true });
  if (dateEl) dateEl.textContent = now.toLocaleDateString(locale, { weekday: "short", day: "2-digit", month: "short" });
};
setInterval(actualizarHora, 1000);
actualizarHora();

document.addEventListener("DOMContentLoaded", () => {
  aplicarTema();

  document.addEventListener("keydown", e => {
    if (e.key === "Escape" && typeof cerrarModal === "function") cerrarModal();
  });

  // ── Cerrar menús con click exterior ──────────────────────────────────────
  document.addEventListener("click", e => {
    ["trustMenu", "histEventoMenu"].forEach(id => {
      const menu = $(id);
      const btnMap = { trustMenu: "trustBtn", histEventoMenu: "histEventoBtn" };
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
