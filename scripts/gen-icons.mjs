// Generates the icon set Tauri needs from pure code — no image deps required.
// Produces a clean, minimalist clipboard glyph on a neutral square.
// Run: npm run gen:icons
import { deflateSync } from "node:zlib";
import { writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const outDir = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../src-tauri/icons",
);
mkdirSync(outDir, { recursive: true });

// --- tiny color helpers ---
const INK = [17, 17, 19, 255]; // near-black square
const BOARD = [250, 250, 250, 255]; // off-white board
const LINE = [161, 161, 170, 255]; // zinc-400 text lines

function blend(dst, src) {
  const a = src[3] / 255;
  for (let i = 0; i < 3; i++) dst[i] = Math.round(src[i] * a + dst[i] * (1 - a));
  dst[3] = Math.max(dst[3], src[3]);
}

function makeCanvas(size) {
  // RGBA, transparent
  return { size, data: new Uint8Array(size * size * 4) };
}

function px(c, x, y, color) {
  if (x < 0 || y < 0 || x >= c.size || y >= c.size) return;
  const i = (y * c.size + x) * 4;
  const dst = [c.data[i], c.data[i + 1], c.data[i + 2], c.data[i + 3]];
  blend(dst, color);
  c.data[i] = dst[0];
  c.data[i + 1] = dst[1];
  c.data[i + 2] = dst[2];
  c.data[i + 3] = dst[3];
}

function roundedRect(c, x0, y0, w, h, r, color) {
  for (let y = y0; y < y0 + h; y++) {
    for (let x = x0; x < x0 + w; x++) {
      // corner rounding
      let dx = 0,
        dy = 0;
      if (x < x0 + r) dx = x0 + r - x;
      else if (x >= x0 + w - r) dx = x - (x0 + w - r) + 1;
      if (y < y0 + r) dy = y0 + r - y;
      else if (y >= y0 + h - r) dy = y - (y0 + h - r) + 1;
      if (dx > 0 && dy > 0 && dx * dx + dy * dy > r * r) continue;
      px(c, x, y, color);
    }
  }
}

function drawIcon(size) {
  const c = makeCanvas(size);
  const u = (n) => Math.round((n / 512) * size); // design at 512, scaled
  // background square
  roundedRect(c, u(36), u(36), u(440), u(440), u(96), INK);
  // board
  roundedRect(c, u(150), u(120), u(212), u(290), u(34), BOARD);
  // clip tab
  roundedRect(c, u(216), u(96), u(80), u(54), u(18), INK);
  roundedRect(c, u(232), u(110), u(48), u(26), u(10), BOARD);
  // text lines
  roundedRect(c, u(186), u(200), u(140), u(20), u(8), LINE);
  roundedRect(c, u(186), u(248), u(140), u(20), u(8), LINE);
  roundedRect(c, u(186), u(296), u(96), u(20), u(8), LINE);
  return c;
}

// --- PNG encoder ---
const crcTable = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const body = Buffer.concat([typeBuf, data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([len, body, crc]);
}

function encodePng(canvas) {
  const { size, data } = canvas;
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  // raw scanlines with filter byte 0
  const raw = Buffer.alloc(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0;
    Buffer.from(data.buffer, y * size * 4, size * 4).copy(
      raw,
      y * (size * 4 + 1) + 1,
    );
  }
  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    chunk("IHDR", ihdr),
    chunk("IDAT", idat),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function encodeIco(png256) {
  // Single 256x256 PNG-in-ICO entry.
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type icon
  header.writeUInt16LE(1, 4); // count
  const entry = Buffer.alloc(16);
  entry[0] = 0; // 0 => 256
  entry[1] = 0;
  entry[2] = 0; // color count
  entry[3] = 0;
  entry.writeUInt16LE(1, 4); // planes
  entry.writeUInt16LE(32, 6); // bpp
  entry.writeUInt32LE(png256.length, 8);
  entry.writeUInt32LE(22, 12); // offset
  return Buffer.concat([header, entry, png256]);
}

const sizes = {
  "32x32.png": 32,
  "128x128.png": 128,
  "128x128@2x.png": 256,
  "icon.png": 512,
  "Square30x30Logo.png": 30,
  "Square44x44Logo.png": 44,
  "Square71x71Logo.png": 71,
  "Square89x89Logo.png": 89,
  "Square107x107Logo.png": 107,
  "Square142x142Logo.png": 142,
  "Square150x150Logo.png": 150,
  "Square284x284Logo.png": 284,
  "Square310x310Logo.png": 310,
  "StoreLogo.png": 50,
};

for (const [name, size] of Object.entries(sizes)) {
  writeFileSync(path.join(outDir, name), encodePng(drawIcon(size)));
}
// Windows .ico (PNG-backed 256px) — required for tauri build on Windows.
writeFileSync(path.join(outDir, "icon.ico"), encodeIco(encodePng(drawIcon(256))));
// macOS placeholder (kept as PNG bytes; not used on Windows builds).
writeFileSync(path.join(outDir, "icon.icns"), encodePng(drawIcon(256)));

console.log("Generated icons in", outDir);
