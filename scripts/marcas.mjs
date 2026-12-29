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
const salida = {};
for (const [id, nombre, patron] of MARCAS) {
  const svg = readFileSync(`${origen}/icons/${id}.svg`, "utf8");
  salida[id] = { nombre, patron, d: svg.match(/ d="([^"]+)"/)[1] };
}
writeFileSync("static/js/vendor/marcas.js",
  `// Generado por scripts/marcas.mjs a partir de Simple Icons. No editar.\nwindow.MARCAS = ${JSON.stringify(salida)};\n`);
