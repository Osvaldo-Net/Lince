// Utilidades compartidas
const $ = id => document.getElementById(id);

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#x27;");
}

// Traducción con texto de reserva mientras los idiomas aún se están cargando.
function txt(clave, reserva) {
  const v = t(clave);
  return v === clave ? reserva : v;
}

function getCsrfToken() {
  return document.querySelector('meta[name="csrf-token"]')?.content || "";
}

async function postJSON(url, body) {
  const res = await fetch(url, {
    method:  "POST",
    headers: {
      "Content-Type": "application/json",
      "X-CSRFToken":  getCsrfToken()
    },
    body: JSON.stringify(body)
  });
  return res.json();
}
