// Genera static/js/vendor/marcas.js con los logotipos de Simple Icons (datos CC0).
// Uso: npm pack simple-icons@16.42.0 && tar xzf simple-icons-*.tgz && node scripts/marcas.mjs package
// Las marcas pertenecen a sus dueños; aquí solo identifican el equipo.
import { readFileSync, writeFileSync } from "node:fs";

// [archivo, nombre visible, patrón para sugerirlo a partir del fabricante]
const MARCAS = [
  ["tplink", "TP-Link", "tp-?link"], ["cisco", "Cisco", "cisco"], ["ubiquiti", "Ubiquiti", "ubiquiti"],
  ["mikrotik", "MikroTik", "mikrotik|routerboard"], ["netgear", "Netgear", "netgear"], ["asus", "ASUS", "asus"],
  ["huawei", "Huawei", "huawei"], ["fortinet", "Fortinet", "fortinet"], ["paloaltonetworks", "Palo Alto", "palo ?alto"],
  ["pfsense", "pfSense", "netgate"], ["opnsense", "OPNsense", "deciso"], ["openwrt", "OpenWrt", ""],
  ["hp", "HP", "hewlett|\\bhp\\b"], ["epson", "Epson", "epson"], ["kyocera", "Kyocera", "kyocera"],
  ["synology", "Synology", "synology"], ["qnap", "QNAP", "qnap"], ["apple", "Apple", "apple"],
  ["samsung", "Samsung", "samsung"], ["xiaomi", "Xiaomi", "xiaomi"], ["motorola", "Motorola", "motorola"],
  ["nokia", "Nokia", "nokia"], ["android", "Android", ""], ["lenovo", "Lenovo", "lenovo"], ["dell", "Dell", "\\bdell\\b"],
  ["intel", "Intel", "\\bintel\\b"], ["linux", "Linux", ""], ["raspberrypi", "Raspberry Pi", "raspberry"],
  ["espressif", "Espressif", "espressif"], ["arduino", "Arduino", "arduino"], ["proxmox", "Proxmox", "proxmox"],
  ["vmware", "VMware", "vmware"], ["docker", "Docker", ""], ["google", "Google", "google"],
  ["sony", "Sony", "\\bsony\\b"], ["lg", "LG", "\\blg\\b"], ["playstation", "PlayStation", ""],
  ["roku", "Roku", "roku"], ["sonos", "Sonos", "sonos"], ["philipshue", "Philips Hue", "philips lighting|signify"],
];

const origen = process.argv[2];
const datos = JSON.parse(readFileSync(`${origen}/data/simple-icons.json`, "utf8"));
const salida = {};
for (const [id, nombre, patron] of MARCAS) {
  const svg = readFileSync(`${origen}/icons/${id}.svg`, "utf8");
  const titulo = svg.match(/<title>([^<]+)</)[1];
  const hex = (datos.icons || datos).find(i => i.title === titulo).hex;
  // Van sobre fondo blanco: un color casi blanco no se vería.
  const [r, g, b] = [0, 2, 4].map(n => parseInt(hex.slice(n, n + 2), 16));
  const color = 0.299 * r + 0.587 * g + 0.114 * b > 220 ? "#000000" : `#${hex}`;
  salida[id] = { nombre, patron, color, d: svg.match(/ d="([^"]+)"/)[1] };
}
writeFileSync("static/js/vendor/marcas.js",
  `// Generado por scripts/marcas.mjs a partir de Simple Icons. No editar.\nwindow.MARCAS = ${JSON.stringify(salida)};\n`);
