#!/usr/bin/env node
/**
 * Generates a crisp, self-hosted 1200x630 OpenGraph PNG (public/assets/og-image.png)
 * using pure Node.js + zlib (zero external dependencies).
 */
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const OUT_PATH = path.resolve(__dirname, '../public/assets/og-image.png');

const WIDTH = 1200;
const HEIGHT = 630;

// RGBA buffer
const buf = Buffer.alloc(WIDTH * HEIGHT * 4);

function setPixel(x, y, r, g, b, a = 255) {
  if (x < 0 || x >= WIDTH || y < 0 || y >= HEIGHT) return;
  const idx = (y * WIDTH + x) * 4;
  if (a === 255) {
    buf[idx] = r;
    buf[idx + 1] = g;
    buf[idx + 2] = b;
    buf[idx + 3] = 255;
  } else {
    const alpha = a / 255;
    const inv = 1 - alpha;
    buf[idx] = Math.round(r * alpha + buf[idx] * inv);
    buf[idx + 1] = Math.round(g * alpha + buf[idx + 1] * inv);
    buf[idx + 2] = Math.round(b * alpha + buf[idx + 2] * inv);
    buf[idx + 3] = 255;
  }
}

function fillRect(x0, y0, w, h, r, g, b, a = 255) {
  for (let y = y0; y < y0 + h; y++) {
    for (let x = x0; x < x0 + w; x++) {
      setPixel(x, y, r, g, b, a);
    }
  }
}

function fillRoundedRect(x0, y0, w, h, radius, r, g, b, a = 255) {
  for (let y = y0; y < y0 + h; y++) {
    for (let x = x0; x < x0 + w; x++) {
      const dx = Math.max(x0 + radius - x, 0, x - (x0 + w - 1 - radius));
      const dy = Math.max(y0 + radius - y, 0, y - (y0 + h - 1 - radius));
      if (dx * dx + dy * dy <= radius * radius) {
        setPixel(x, y, r, g, b, a);
      }
    }
  }
}

// 1. Background #0D0D10 with subtle radial purple glow
for (let y = 0; y < HEIGHT; y++) {
  for (let x = 0; x < WIDTH; x++) {
    const d = Math.hypot((x - 260) / 520, (y - 315) / 380);
    const glow = Math.max(0, 1 - d) ** 2;
    const r = Math.min(255, Math.round(13 + glow * 34));
    const g = Math.min(255, Math.round(13 + glow * 20));
    const b = Math.min(255, Math.round(16 + glow * 85));
    setPixel(x, y, r, g, b, 255);
  }
}

// 2. Top gradient accent bar (#c13cff -> #633BFF -> #56d8fb)
for (let x = 0; x < WIDTH; x++) {
  const t = x / WIDTH;
  let r, g, b;
  if (t < 0.5) {
    const k = t * 2;
    r = Math.round(193 + (99 - 193) * k);
    g = Math.round(60 + (59 - 60) * k);
    b = Math.round(255 + (255 - 255) * k);
  } else {
    const k = (t - 0.5) * 2;
    r = Math.round(99 + (86 - 99) * k);
    g = Math.round(59 + (216 - 59) * k);
    b = Math.round(255 + (251 - 255) * k);
  }
  for (let y = 0; y < 8; y++) {
    setPixel(x, y, r, g, b, 255);
  }
}

// 3. Main card container (#141417 with #303036 border)
fillRoundedRect(64, 72, 1072, 486, 28, 48, 48, 54, 255);
fillRoundedRect(66, 74, 1068, 482, 26, 20, 20, 23, 255);

// 4. Composite official ZeroLog crystal ZL logo (public/assets/icon-192.png)
function paethPredictor(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

function decodePng(filePath) {
  const data = fs.readFileSync(filePath);
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (!data.subarray(0, 8).equals(sig)) {
    throw new Error(`Invalid PNG signature in ${filePath}`);
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatChunks = [];
  while (offset < data.length) {
    const len = data.readUInt32BE(offset);
    const type = data.subarray(offset + 4, offset + 8).toString('ascii');
    const chunkData = data.subarray(offset + 8, offset + 8 + len);
    offset += 12 + len;
    if (type === 'IHDR') {
      width = chunkData.readUInt32BE(0);
      height = chunkData.readUInt32BE(4);
      bitDepth = chunkData[8];
      colorType = chunkData[9];
    } else if (type === 'IDAT') {
      idatChunks.push(chunkData);
    } else if (type === 'IEND') {
      break;
    }
  }
  if (bitDepth !== 8 || (colorType !== 2 && colorType !== 6)) {
    throw new Error(`Unsupported PNG format in ${filePath}: bitDepth=${bitDepth}, colorType=${colorType}`);
  }
  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const raw = zlib.inflateSync(Buffer.concat(idatChunks));
  const pixels = Buffer.alloc(height * stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const rowIn = y * (stride + 1) + 1;
    const rowOut = y * stride;
    for (let i = 0; i < stride; i++) {
      const xVal = raw[rowIn + i];
      const a = i >= bpp ? pixels[rowOut + i - bpp] : 0;
      const b = y > 0 ? pixels[rowOut - stride + i] : 0;
      const c = y > 0 && i >= bpp ? pixels[rowOut - stride + i - bpp] : 0;
      let recon;
      if (filter === 0) recon = xVal;
      else if (filter === 1) recon = (xVal + a) & 0xff;
      else if (filter === 2) recon = (xVal + b) & 0xff;
      else if (filter === 3) recon = (xVal + ((a + b) >> 1)) & 0xff;
      else if (filter === 4) recon = (xVal + paethPredictor(a, b, c)) & 0xff;
      else throw new Error(`Unsupported PNG filter ${filter}`);
      pixels[rowOut + i] = recon;
    }
  }
  return { width, height, bpp, pixels };
}

const OFFICIAL_ICON_PATH = path.resolve(__dirname, '../public/assets/icon-192.png');
const logo = decodePng(OFFICIAL_ICON_PATH);
const ix = 130;
const iy = Math.round((HEIGHT - logo.height) / 2);
const logoRadius = 28;
for (let y = 0; y < logo.height; y++) {
  for (let x = 0; x < logo.width; x++) {
    const dx = Math.max(logoRadius - x, 0, x - (logo.width - 1 - logoRadius));
    const dy = Math.max(logoRadius - y, 0, y - (logo.height - 1 - logoRadius));
    const dist = Math.hypot(dx, dy);
    if (dist <= logoRadius + 0.5) {
      const edgeAlpha = dist <= logoRadius - 0.5 ? 1 : Math.max(0, logoRadius + 0.5 - dist);
      const idx = (y * logo.width + x) * logo.bpp;
      const r = logo.pixels[idx];
      const g = logo.pixels[idx + 1];
      const b = logo.pixels[idx + 2];
      const srcAlpha = logo.bpp === 4 ? logo.pixels[idx + 3] : 255;
      setPixel(ix + x, iy + y, r, g, b, Math.round(srcAlpha * edgeAlpha));
    }
  }
}

// 5. Minimalist bitmap 5x7 font renderer for crisp OG text
const FONT = {
  A: ['01110', '10001', '10001', '11111', '10001', '10001', '10001'],
  B: ['11110', '10001', '10001', '11110', '10001', '10001', '11110'],
  C: ['01111', '10000', '10000', '10000', '10000', '10000', '01111'],
  D: ['11110', '10001', '10001', '10001', '10001', '10001', '11110'],
  E: ['11111', '10000', '10000', '11110', '10000', '10000', '11111'],
  F: ['11111', '10000', '10000', '11110', '10000', '10000', '10000'],
  G: ['01111', '10000', '10000', '10111', '10001', '10001', '01110'],
  H: ['10001', '10001', '10001', '11111', '10001', '10001', '10001'],
  I: ['01110', '00100', '00100', '00100', '00100', '00100', '01110'],
  J: ['00111', '00010', '00010', '00010', '10010', '10010', '01100'],
  K: ['10001', '10010', '10100', '11000', '10100', '10010', '10001'],
  L: ['10000', '10000', '10000', '10000', '10000', '10000', '11111'],
  M: ['10001', '11011', '10101', '10101', '10001', '10001', '10001'],
  N: ['10001', '11001', '10101', '10011', '10001', '10001', '10001'],
  O: ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
  P: ['11110', '10001', '10001', '11110', '10000', '10000', '10000'],
  R: ['11110', '10001', '10001', '11110', '10100', '10010', '10001'],
  S: ['01111', '10000', '10000', '01110', '00001', '00001', '11110'],
  T: ['11111', '00100', '00100', '00100', '00100', '00100', '00100'],
  U: ['10001', '10001', '10001', '10001', '10001', '10001', '01110'],
  V: ['10001', '10001', '10001', '10001', '10001', '01010', '00100'],
  W: ['10001', '10001', '10001', '10101', '10101', '11011', '10001'],
  X: ['10001', '10001', '01010', '00100', '01010', '10001', '10001'],
  Y: ['10001', '10001', '01010', '00100', '00100', '00100', '00100'],
  Z: ['11111', '00001', '00010', '00100', '01000', '10000', '11111'],
  '0': ['01110', '10011', '10101', '10101', '11001', '10001', '01110'],
  '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': ['01110', '10001', '00001', '00110', '01000', '10000', '11111'],
  '3': ['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  '/': ['00001', '00010', '00010', '00100', '01000', '01000', '10000'],
  '-': ['00000', '00000', '00000', '11111', '00000', '00000', '00000'],
  '.': ['00000', '00000', '00000', '00000', '00000', '01100', '01100'],
  '%': ['11001', '11010', '00010', '00100', '01000', '01011', '10011'],
  ' ': ['00000', '00000', '00000', '00000', '00000', '00000', '00000'],
};

function drawText(text, startX, startY, scale, r, g, b) {
  let cursorX = startX;
  for (const ch of text.toUpperCase()) {
    const glyph = FONT[ch] || FONT[' '];
    for (let row = 0; row < glyph.length; row++) {
      for (let col = 0; col < glyph[row].length; col++) {
        if (glyph[row][col] === '1') {
          fillRect(cursorX + col * scale, startY + row * scale, scale, scale, r, g, b);
        }
      }
    }
    cursorX += 6 * scale;
  }
}

// Brand label pill
fillRoundedRect(380, 170, 290, 42, 21, 99, 59, 255, 45);
drawText('ZEROLOG PUBLIC GOOD', 402, 183, 2, 186, 170, 255);

// Main Title
drawText('PIPELINE', 380, 240, 8, 250, 250, 250);
drawText('CONVERTER', 380, 314, 8, 250, 250, 250);

// Subtitle & Platform tags
drawText('12 CI/CD PLATFORMS - 132 DIRECTIONS', 380, 404, 3, 161, 161, 170);
drawText('100% LOCAL IN WEBASSEMBLY - ZERO UPLOADS', 380, 448, 2, 110, 231, 183);

// Footer domain
drawText('PIPELINE-CONVERTER.ZEROLOG.CH', 380, 496, 2, 125, 211, 252);

// Encode PNG (RGBA, bit depth 8, color type 6)
function crc32(data) {
  let c = 0xffffffff;
  for (let i = 0; i < data.length; i++) {
    c ^= data[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const typeBuf = Buffer.from(type, 'ascii');
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(WIDTH, 0);
ihdr.writeUInt32BE(HEIGHT, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA
ihdr[10] = 0;
ihdr[11] = 0;
ihdr[12] = 0;

const rawRows = Buffer.alloc(HEIGHT * (1 + WIDTH * 4));
for (let y = 0; y < HEIGHT; y++) {
  const rowStart = y * (1 + WIDTH * 4);
  rawRows[rowStart] = 0; // filter type None
  buf.copy(rawRows, rowStart + 1, y * WIDTH * 4, (y + 1) * WIDTH * 4);
}
const compressed = zlib.deflateSync(rawRows, { level: 9 });

const png = Buffer.concat([
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
  makeChunk('IHDR', ihdr),
  makeChunk('IDAT', compressed),
  makeChunk('IEND', Buffer.alloc(0)),
]);

fs.mkdirSync(path.dirname(OUT_PATH), { recursive: true });
fs.writeFileSync(OUT_PATH, png);
console.log(`Generated ${OUT_PATH} (${png.length} bytes)`);
