// Antigravity Panel homepage: nav shading on scroll, scroll reveals, and the opening page's particles.
// Shared by / and /en/; every language-specific string and URL lives in the HTML.
(() => {
  'use strict';

  // The nav gets its frosted bar once the page moves.
  const nav = document.querySelector('.nav');
  const shade = () => nav.classList.toggle('scrolled', scrollY > 8);
  addEventListener('scroll', shade, { passive: true });
  shade();

  // Reveal blocks as they enter the viewport (skipped when motion is reduced).
  const items = document.querySelectorAll('.rv');
  if (!('IntersectionObserver' in window) || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    items.forEach((el) => el.classList.add('in'));
  } else {
    document.documentElement.classList.add('has-reveals');
    const io = new IntersectionObserver((entries) => {
      for (const e of entries) if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
    }, { rootMargin: '0px 0px -8% 0px', threshold: 0.12 });
    items.forEach((el) => io.observe(el));
  }
  // Opening page: the film's end card. Play its entrance, then run the same particle field:
  // short dashes drift outward from a clear centre and curl slowly; colour follows direction
  // (blue up-right, violet up-left, red left, amber low-left), with a sparse grey dust in the gaps.
  const intro = document.querySelector('.intro');
  if (intro) requestAnimationFrame(() => intro.classList.add('on'));
  const fxEl = intro && intro.querySelector('.intro-fx');
  if (fxEl && fxEl.getContext) {
    const fx = fxEl.getContext('2d');
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const HUES = [[0, '#4C7CF6'], [0.18, '#5A6BEA'], [0.36, '#8B55D0'], [0.5, '#D24A63'], [0.62, '#F0883A'], [0.76, '#C64F8F'], [0.9, '#6E5FDC'], [1, '#4C7CF6']];
    const color = (a) => {
      const u = ((a / (Math.PI * 2)) % 1 + 1) % 1;
      for (let i = 1; i < HUES.length; i++) {
        if (u <= HUES[i][0]) {
          const [u0, c0] = HUES[i - 1], [u1, c1] = HUES[i];
          const f = (u - u0) / (u1 - u0), p = (c, k) => parseInt(c.slice(k, k + 2), 16);
          return [1, 3, 5].map((k) => Math.round(p(c0, k) + (p(c1, k) - p(c0, k)) * f));
        }
      }
      return [76, 124, 246];
    };
    const seed = (d) => {
      const a = Math.random() * Math.PI * 2, dust = Math.random() < 0.3;
      return { a, d: d ?? 0.18 + Math.random() * 0.95, v: 0.014 + Math.random() * 0.018, w: (Math.random() - 0.5) * 0.05,
        dust, alpha: dust ? 0.18 + Math.random() * 0.2 : 0.45 + Math.random() * 0.5, len: 0.6 + Math.random() * 0.8, rgb: dust ? [150, 150, 158] : color(a) };
    };
    // The film draws on a 1920-wide stage; keep its dash sizes and density at this width
    // (scaled like the film on smaller screens, but not below half size on phones).
    let W = 0, H = 0, dots = [], raf = 0, t0 = 0, last = 0, shown = false;
    function size() {
      const r = fxEl.getBoundingClientRect(), dpr = Math.min(2, devicePixelRatio || 1);
      const s = Math.min(1, Math.max(0.5, r.width / 1920));
      W = r.width / s; H = r.height / s;
      fxEl.width = Math.round(r.width * dpr); fxEl.height = Math.round(r.height * dpr);
      fx.setTransform(dpr * s, 0, 0, dpr * s, 0, 0);
      const n = Math.round(W * H / 2300);
      while (dots.length < n) dots.push(seed());
      dots.length = n;
    }
    function draw(now, dt) {
      const fade = still ? 1 : Math.min(1, (now - t0) / 1600);
      const R = Math.hypot(W, H) / 2, cx = W / 2, cy = H / 2;
      fx.clearRect(0, 0, W, H);
      fx.lineCap = 'round';
      for (const p of dots) {
        p.d += p.v * (0.35 + p.d) * dt;
        p.a += p.w * dt;
        if (p.d > 1.08) Object.assign(p, seed(0.16 + Math.random() * 0.12));
        // Clear centre for the title, soft fade at the frame edge.
        const inner = Math.min(1, Math.max(0, (p.d - 0.2) / 0.24)), k = p.alpha * inner * inner * fade;
        if (k < 0.01) continue;
        const r = p.d * R, x = cx + Math.cos(p.a) * r, y = cy + Math.sin(p.a) * r * 0.92;
        fx.strokeStyle = `rgba(${p.rgb[0]},${p.rgb[1]},${p.rgb[2]},${k.toFixed(3)})`;
        if (p.dust) {
          fx.lineWidth = 1.6;
          fx.beginPath(); fx.moveTo(x, y); fx.lineTo(x + 0.01, y); fx.stroke();
          continue;
        }
        const L = (3 + 9 * p.d) * p.len, ux = Math.cos(p.a + 0.18), uy = Math.sin(p.a + 0.18);
        fx.lineWidth = 2.2 + 1.4 * p.d;
        fx.beginPath(); fx.moveTo(x - ux * L / 2, y - uy * L / 2); fx.lineTo(x + ux * L / 2, y + uy * L / 2); fx.stroke();
      }
    }
    function frame(now) {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      draw(now, dt);
      raf = shown ? requestAnimationFrame(frame) : 0;
    }
    size();
    t0 = last = performance.now();
    if (still) draw(t0, 0);
    new ResizeObserver(() => { size(); if (still || !raf) draw(performance.now(), 0); }).observe(fxEl);
    // Only animate while the opening page is on screen.
    if (!still) new IntersectionObserver(([e]) => {
      shown = e.isIntersecting;
      if (shown && !raf) { last = performance.now(); raf = requestAnimationFrame(frame); }
    }).observe(intro);
  }
})();
