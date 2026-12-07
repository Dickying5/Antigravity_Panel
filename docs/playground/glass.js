// Shared zero-WebGL SVG Liquid Glass optical engine for the panel and toast.
// Generates a true Snell's Law convex meniscus displacement map per surface size
// and blits decoded desktop captures in-place onto a single 2D canvas texture,
// bypassing Blink's URL MemoryCache and Chromium's historical GpuImageDecodeCache.

const mapCache = new Map();
const MAX_MAPS = 8;
const GLASS_IOR = 1.52;
let decodeScratch = new Uint8Array(65536);
let fallbackImage = null;

function displacementMap(w, h, cornerRadius, bevelWidth) {
  const key = `${w}x${h}:${cornerRadius}:${bevelWidth}`;
  const cached = mapCache.get(key);
  if (cached) return cached;

  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  const img = ctx.createImageData(w, h);
  // Neutral displacement (128, 128) in the flat core; bend light only across the curved meniscus.
  new Uint32Array(img.data.buffer).fill(0xff808080);

  const cx = w / 2 - 0.5;
  const cy = h / 2 - 0.5;
  const hx = w / 2 - cornerRadius;
  const hy = h / 2 - cornerRadius;

  for (let y = 0; y < h; y++) {
    const ry = y - cy;
    const ay = Math.abs(ry) - hy;
    for (let x = 0; x < w; x++) {
      const rx = x - cx;
      const ax = Math.abs(rx) - hx;

      // Exact rounded-rectangle SDF distance inward from the border.
      let depth, nx = 0, ny = 0;
      if (ax > 0 && ay > 0) {
        const len = Math.hypot(ax, ay);
        depth = cornerRadius - len;
        nx = Math.sign(rx) * ax / len;
        ny = Math.sign(ry) * ay / len;
      } else if (ax > ay) {
        depth = cornerRadius - ax;
        nx = Math.sign(rx);
      } else {
        depth = cornerRadius - ay;
        ny = Math.sign(ry);
      }

      if (depth <= -2 || depth >= bevelWidth) continue;

      // Snell's Law convex glass meniscus: flat toward the core, steep optical bend near the lip.
      const u = 1 - Math.max(0, depth) / bevelWidth;
      const sinTheta = Math.min(0.955, u * u * 0.955);
      const thetaI = Math.asin(sinTheta);
      const thetaT = Math.asin(sinTheta / GLASS_IOR);
      const deflection = Math.min(1, Math.tan(thetaI - thetaT) / 0.82);
      const power = 127 * deflection;

      const pixel = (y * w + x) * 4;
      img.data[pixel] = Math.round(128 - nx * power);
      img.data[pixel + 1] = Math.round(128 - ny * power);
    }
  }

  ctx.putImageData(img, 0, 0);
  const url = canvas.toDataURL('image/png');
  if (mapCache.size >= MAX_MAPS) mapCache.delete(mapCache.keys().next().value);
  mapCache.set(key, url);
  return url;
}

function smoothstep(edge0, edge1, x) {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

function dataUrlToBlob(dataUrl) {
  const comma = dataUrl.indexOf(',');
  if (comma === -1) return null;
  const header = dataUrl.slice(5, comma);
  const semi = header.indexOf(';');
  const mime = semi === -1 ? (header || 'image/png') : header.slice(0, semi);
  const b64 = dataUrl.slice(comma + 1);
  const maxBytes = Math.ceil(b64.length * 0.75) + 4;
  if (decodeScratch.length < maxBytes) {
    decodeScratch = new Uint8Array(Math.max(maxBytes, decodeScratch.length * 2));
  }
  let len = 0;
  if (typeof decodeScratch.setFromBase64 === 'function') {
    len = decodeScratch.setFromBase64(b64).written;
  } else {
    const bin = atob(b64);
    len = bin.length;
    for (let i = 0; i < len; i++) decodeScratch[i] = bin.charCodeAt(i);
  }
  return new Blob([decodeScratch.subarray(0, len)], { type: mime });
}

async function decodeFrame(dataUrl) {
  if (typeof createImageBitmap === 'function') {
    const blob = dataUrlToBlob(dataUrl);
    if (!blob) return null;
    const bmp = await createImageBitmap(blob);
    return { source: bmp, width: bmp.width, height: bmp.height, close: () => bmp.close() };
  }
  if (!fallbackImage) fallbackImage = new Image();
  fallbackImage.src = dataUrl;
  await fallbackImage.decode();
  return {
    source: fallbackImage,
    width: fallbackImage.naturalWidth,
    height: fallbackImage.naturalHeight,
    close: () => fallbackImage.removeAttribute('src'),
  };
}

function mountSurface(element, filter, cornerRadius, bevelWidth) {
  element.prepend(document.getElementById('glassLayers').content.cloneNode(true));
  const canvas = element.querySelector('.liquid-backdrop-img');
  const ctx = canvas.getContext('2d');
  const map = filter.querySelector('feImage');
  let lastSize = '';

  function syncBounds() {
    const w = element.offsetWidth;
    const h = element.offsetHeight;
    const size = `${w}x${h}`;
    if (!w || !h || size === lastSize) return;
    const r = Math.min(cornerRadius, w / 2, h / 2);
    const b = Math.min(bevelWidth, w / 2, h / 2);
    const url = displacementMap(w, h, r, b);
    if (!url) return;
    lastSize = size;
    map.setAttribute('width', w);
    map.setAttribute('height', h);
    map.setAttribute('href', url);
  }

  return { element, canvas, ctx, revision: 0, syncBounds };
}

export function createGlass(panel, toast) {
  const stage = panel.parentElement || document.documentElement;
  const mainFilter = document.getElementById('apple-liquid-glass');
  const toastFilter = mainFilter.cloneNode(true);
  toastFilter.id = 'toast-liquid-glass';
  for (const channel of toastFilter.querySelectorAll('feDisplacementMap')) {
    channel.setAttribute('scale', Math.round(Number(channel.getAttribute('scale')) * 0.48));
  }
  mainFilter.after(toastFilter);

  const main = mountSurface(panel, mainFilter, 28, 14);
  const notice = mountSurface(toast, toastFilter, 14, 8);
  let frame = null;
  let latestRevision = 0;

  function applyLight(meta) {
    const luma = typeof meta.edge_luma === 'number' ? meta.edge_luma : 0;
    const light = smoothstep(0.60, 0.92, luma);
    stage.style.setProperty('--glass-light', light.toFixed(3));
  }

  function blitSurface(surface, source, width, height, meta) {
    if (!surface.ctx) return;
    const scale = meta.scale_factor || window.devicePixelRatio || 1;
    const cssHeight = `${meta.phys_height / scale}px`;
    if (surface.canvas.style.height !== cssHeight) surface.canvas.style.height = cssHeight;
    if (surface.canvas.width !== width || surface.canvas.height !== height) {
      surface.canvas.width = width;
      surface.canvas.height = height;
    }
    surface.ctx.drawImage(source, 0, 0);
    surface.revision = meta.revision;
  }

  function clearSurface(surface) {
    if (surface.canvas.width || surface.canvas.height) {
      surface.canvas.width = 0;
      surface.canvas.height = 0;
    }
    surface.revision = 0;
  }

  function syncToast() {
    notice.syncBounds();
    if (toast.hidden || !frame?.includes_toast || !main.canvas.width) {
      clearSurface(notice);
      return;
    }
    notice.canvas.style.left = `${-toast.offsetLeft}px`;
    notice.canvas.style.top = `${-toast.offsetTop}px`;
    if (notice.revision !== frame.revision) {
      blitSurface(notice, main.canvas, main.canvas.width, main.canvas.height, frame);
    }
  }

  if (window.ResizeObserver) {
    const observer = new ResizeObserver((entries) => {
      for (const { target } of entries) {
        if (target === main.element) main.syncBounds();
        else syncToast();
      }
    });
    observer.observe(panel);
    observer.observe(toast);
  }
  main.syncBounds();
  stage.style.setProperty('--glass-light', '0');

  return {
    get revision() { return latestRevision; },
    async apply(capture) {
      if (!capture?.data_url || capture.revision <= latestRevision) return;
      const meta = {
        revision: capture.revision,
        phys_height: capture.phys_height,
        scale_factor: capture.scale_factor,
        includes_toast: Boolean(capture.includes_toast),
        edge_luma: capture.edge_luma,
      };
      latestRevision = meta.revision;
      let decoded = null;
      try {
        decoded = await decodeFrame(capture.data_url);
        if (!decoded || meta.revision !== latestRevision) return;
        frame = meta;
        applyLight(meta);
        blitSurface(main, decoded.source, decoded.width, decoded.height, meta);
        syncToast();
      } catch {
        if (latestRevision === meta.revision) latestRevision = frame?.revision ?? 0;
      } finally {
        decoded?.close();
      }
    },
    syncToast,
  };
}
