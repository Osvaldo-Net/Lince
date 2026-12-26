// ── Modal puertos ─────────────────────────────────────────────────────────
function cerrarModal() { $("modal-puertos")?.classList.add("hidden"); }

// ── Puertos (filas .puerto-row definidas en _modal_puertos.html) ─────────
function verPuertos(ip) {
  const modal = $("modal-puertos");
  const cont  = $("contenido-puertos");
  cont.innerHTML = `<div class="flex flex-col items-center gap-2 py-5 text-slate-400" style="font-size:13px">
    <i data-lucide="scan-search" class="animate-pulse w-6 h-6"></i>
    ${t("scanning_ports").replace("{{ip}}", esc(ip))}
  </div>`;
  modal.classList.remove("hidden");
  if (typeof lucide !== "undefined") lucide.createIcons();

  postJSON("/api/puertos", { ip })
    .then(data => {
      if (!data.success) throw new Error(data.message);
      cont.innerHTML = data.puertos.length === 0
        ? `<div class="flex items-center gap-2.5 text-slate-600 dark:text-slate-300" style="font-size:14px">
             <i data-lucide="check-circle" class="w-4 h-4 flex-shrink-0 text-brand-500"></i> ${t("no_ports").replace("{{ip}}", esc(ip))}
           </div>`
        : `<p class="tabular-nums text-slate-400 mb-1" style="font-size:13px">${esc(ip)}</p>`
          + data.puertos.map(p =>
              `<div class="puerto-row">
                 <span>${esc(p.puerto)}</span>
                 <span class="svc">${esc(p.servicio)}</span>
               </div>`
            ).join("");
      if (typeof lucide !== "undefined") lucide.createIcons();
    })
    .catch(() => {
      cont.innerHTML = `<div class="flex items-center gap-2.5 text-rose-600 dark:text-rose-300" style="font-size:14px">
        <i data-lucide="x-circle" class="w-4 h-4 flex-shrink-0"></i> ${t("error_ports").replace("{{ip}}", esc(ip))}
      </div>`;
      if (typeof lucide !== "undefined") lucide.createIcons();
    });
}
