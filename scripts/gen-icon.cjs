
const zlib = require("zlib");
const fs = require("fs");
const W = 512, H = 512;
const raw = Buffer.alloc((W * 4 + 1) * H);
for (let y = 0; y < H; y++) {
  const row = y * (W * 4 + 1);
  raw[row] = 0;
  for (let x = 0; x < W; x++) {
    const i = row + 1 + x * 4;
    // 蓝色圆角方块背景 + 白色播放三角
    const cx = x - W / 2, cy = y - H / 2;
    const inRounded = Math.abs(cx) < 220 && Math.abs(cy) < 220;
    let r = 0, g = 0, b = 0, a = 0;
    if (inRounded) {
      r = 64; g = 128; b = 255; a = 255;
      // 三角形: 顶点 (0,-120), (-130,110), (170,0) 简化用叉积判断
      const px = x - 200, py = y - 256;
      const inTri = px >= 60 && px <= 360 && Math.abs(py) <= (360 - px) * 0.62;
      if (inTri) { r = 255; g = 255; b = 255; }
    }
    raw[i] = r; raw[i+1] = g; raw[i+2] = b; raw[i+3] = a;
  }
}
function crc32(buf) {
  let c, crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = c ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const t = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(Buffer.concat([t, data])));
  return Buffer.concat([len, t, data, crc]);
}
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(W, 0); ihdr.writeUInt32BE(H, 4); ihdr[8] = 8; ihdr[9] = 6;
const png = Buffer.concat([
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
  chunk("IHDR", ihdr),
  chunk("IDAT", zlib.deflateSync(raw)),
  chunk("IEND", Buffer.alloc(0)),
]);
fs.writeFileSync("app-icon.png", png);
console.log("png", png.length);
