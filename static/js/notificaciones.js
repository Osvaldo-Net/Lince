// ══════════════════════════════════════════
// NOTIFICACIONES (tonos apagados)
// ══════════════════════════════════════════
const COLORES_NOTI = {
  info:    "bg-white text-slate-700 border border-slate-200 dark:bg-dark3 dark:text-slate-200 dark:border-slate-700",
  success: "bg-brand-50 text-brand-700 border border-brand-100 dark:bg-brand-500/10 dark:text-brand-400 dark:border-brand-500/20",
  error:   "bg-[#fdf4f5] text-[#9f3a4a] border border-[#f3d9dd] dark:bg-rose-500/10 dark:text-rose-300 dark:border-rose-500/20",
  warning: "bg-[#fcf9f2] text-[#8a6a1f] border border-[#efe3c6] dark:bg-amber-500/10 dark:text-amber-300 dark:border-amber-500/20"
};
let _notiTimer = null;

function mostrarNotificacion(html, tipo = "info") {
  const noti = document.getElementById("notificacion");
  if (!noti) return;
  noti.innerHTML = html;
  noti.className = `fixed bottom-5 right-5 px-4 py-3 rounded-xl shadow-lg z-[70]
    text-[13px] font-medium max-w-xs w-full transition-all duration-300 ${COLORES_NOTI[tipo]}`;
  noti.classList.remove("hidden");
  if (typeof lucide !== "undefined") lucide.createIcons();
  clearTimeout(_notiTimer);
  _notiTimer = setTimeout(() => noti.classList.add("hidden"), 4000);
}
