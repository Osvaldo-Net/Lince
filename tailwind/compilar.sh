#!/bin/sh
# Regenera el CSS de Tailwind. Ejecutar tras añadir o cambiar clases en plantillas o JS.
set -e
cd "$(dirname "$0")/.."
for n in app auth; do
  npx --yes tailwindcss@3.4.19 -c "tailwind/$n.config.js" -i tailwind/base.css -o "static/css/tailwind/$n.css" --minify
done
