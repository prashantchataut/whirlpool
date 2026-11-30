import { memo, useEffect, useRef } from "react";
import { WP_BY_ID, type LiveKind, type Palette } from "./data";

type Ctx2 = CanvasRenderingContext2D;
interface Scene {
  frame: (ctx: Ctx2, t: number, dt: number, w: number, h: number, pal: Palette) => void;
  resize?: (w: number, h: number) => void;
}
const rnd = (a: number, b: number) => a + Math.random() * (b - a);
const rgba = (c: number[], a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;

function rain(): Scene {
  let drops: { x: number; y: number; l: number; v: number }[] = [];
  let flash = 0, nextBolt = 2.5, bolt: [number, number][] = [];
  return {
    resize(w, h) {
      drops = Array.from({ length: Math.round((w * h) / 7000) }, () => ({ x: rnd(0, w), y: rnd(0, h), l: rnd(10, 26), v: rnd(900, 1500) }));
    },
    frame(ctx, t, dt, w, h) {
      ctx.clearRect(0, 0, w, h);
      if (t > nextBolt) {
        nextBolt = t + rnd(4.5, 9);
        flash = 1;
        let x = rnd(w * 0.2, w * 0.8), y = 0;
        bolt = [[x, y]];
        while (y < h * 0.46) { x += rnd(-26, 26); y += rnd(14, 34); bolt.push([x, y]); }
      }
      if (flash > 0.001) {
        const f = flash * (0.6 + 0.4 * Math.sin(t * 60));
        const g = ctx.createLinearGradient(0, 0, 0, h);
        g.addColorStop(0, `rgba(190,220,255,${0.34 * f})`);
        g.addColorStop(1, `rgba(120,160,210,${0.06 * f})`);
        ctx.fillStyle = g;
        ctx.fillRect(0, 0, w, h);
        ctx.strokeStyle = `rgba(235,245,255,${0.85 * flash})`;
        ctx.lineWidth = 1.6;
        ctx.shadowColor = "rgba(160,200,255,.9)";
        ctx.shadowBlur = 14;
        ctx.beginPath();
        bolt.forEach(([bx, by], i) => (i ? ctx.lineTo(bx, by) : ctx.moveTo(bx, by)));
        ctx.stroke();
        ctx.shadowBlur = 0;
        flash *= Math.pow(0.0009, dt);
      }
      ctx.strokeStyle = "rgba(185,210,235,.28)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (const d of drops) {
        d.y += d.v * dt;
        d.x -= d.v * dt * 0.18;
        if (d.y > h) { d.y = -d.l; d.x = rnd(0, w * 1.2); }
        ctx.moveTo(d.x, d.y);
        ctx.lineTo(d.x + d.l * 0.18, d.y - d.l);
      }
      ctx.stroke();
    },
  };
}

function halftone(): Scene {
  let embers: { x: number; y: number; r: number; v: number; ph: number; c: number }[] = [];
  return {
    resize(w, h) {
      embers = Array.from({ length: 46 }, () => ({ x: rnd(0, w), y: rnd(0, h), r: rnd(1.5, 4.5), v: rnd(18, 54), ph: rnd(0, 6.28), c: Math.random() }));
    },
    frame(ctx, t, dt, w, h, pal) {
      ctx.clearRect(0, 0, w, h);
      const step = 22;
      const pa = new Path2D(), pb = new Path2D();
      for (let y = step / 2; y < h; y += step) {
        for (let x = step / 2 + ((y / step) % 2 ? step / 2 : 0); x < w; x += step) {
          const v = 0.5 + 0.5 * Math.sin(x * 0.0042 + t * 0.55 + Math.sin(y * 0.003 + t * 0.35) * 2.2) * Math.cos(y * 0.0048 - t * 0.28);
          const r = step * 0.46 * Math.pow(v, 2.4);
          if (r < 0.7) continue;
          (((x + y) / step) % 2 < 1 ? pa : pb).moveTo(x + r, y), (((x + y) / step) % 2 < 1 ? pa : pb).arc(x, y, r, 0, 6.283);
        }
      }
      ctx.globalCompositeOperation = "lighter";
      ctx.fillStyle = rgba(pal.accent, 0.2);
      ctx.fill(pa);
      ctx.fillStyle = rgba(pal.glow, 0.2);
      ctx.fill(pb);
      for (const e of embers) {
        e.y -= e.v * dt;
        e.x += Math.sin(t * 0.9 + e.ph) * 14 * dt;
        if (e.y < -10) { e.y = h + 10; e.x = rnd(0, w); }
        const g = ctx.createRadialGradient(e.x, e.y, 0, e.x, e.y, e.r * 4);
        const c = e.c > 0.5 ? pal.accent : pal.glow;
        g.addColorStop(0, rgba(c, 0.9));
        g.addColorStop(1, rgba(c, 0));
        ctx.fillStyle = g;
        ctx.fillRect(e.x - e.r * 4, e.y - e.r * 4, e.r * 8, e.r * 8);
      }
      ctx.globalCompositeOperation = "source-over";
    },
  };
}

function aurora(): Scene {
  let stars: { x: number; y: number; r: number; ph: number }[] = [];
  const sprites = new Map<string, HTMLCanvasElement>();
  const sprite = (c: number[]) => {
    const k = c.join();
    let s = sprites.get(k);
    if (!s) {
      s = document.createElement("canvas");
      s.width = 1; s.height = 128;
      const g = s.getContext("2d")!;
      const gr = g.createLinearGradient(0, 0, 0, 128);
      gr.addColorStop(0, rgba(c, 0));
      gr.addColorStop(0.7, rgba(c, 0.55));
      gr.addColorStop(0.92, rgba(c, 0.9));
      gr.addColorStop(1, rgba(c, 0));
      g.fillStyle = gr;
      g.fillRect(0, 0, 1, 128);
      sprites.set(k, s);
    }
    return s;
  };
  return {
    resize(w, h) {
      stars = Array.from({ length: Math.round((w * h) / 4200) }, () => ({ x: rnd(0, w), y: rnd(0, h * 0.8), r: rnd(0.4, 1.3), ph: rnd(0, 6.28) }));
    },
    frame(ctx, t, _dt, w, h, pal) {
      ctx.clearRect(0, 0, w, h);
      for (const s of stars) {
        ctx.fillStyle = `rgba(255,255,255,${0.25 + 0.45 * (0.5 + 0.5 * Math.sin(t * 0.8 + s.ph))})`;
        ctx.fillRect(s.x, s.y, s.r, s.r);
      }
      ctx.globalCompositeOperation = "lighter";
      const cols = [pal.accent, pal.glow, [150, 120, 255]];
      cols.forEach((c, i) => {
        const sp = sprite(c);
        ctx.globalAlpha = 0.5 - i * 0.08;
        for (let x = 0; x < w; x += 4) {
          const u = x / w;
          const y = h * (0.28 + i * 0.07) + Math.sin(u * 5 + t * (0.22 + i * 0.07) + i * 2) * h * 0.07 + Math.sin(u * 11 - t * 0.31) * h * 0.025;
          const hh = h * (0.34 + 0.12 * Math.sin(u * 3 + t * 0.2 + i));
          ctx.drawImage(sp, x, y - hh * 0.7, 5, hh);
        }
      });
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = "source-over";
    },
  };
}

function glass(): Scene {
  type Bead = { x: number; y: number; r: number; v: number; slide: number; trail: [number, number][] };
  let beads: Bead[] = [];
  const mk = (w: number, h: number): Bead => ({ x: rnd(0, w), y: rnd(0, h), r: rnd(2, 7), v: 0, slide: rnd(0.2, 5), trail: [] });
  return {
    resize(w, h) {
      beads = Array.from({ length: Math.round((w * h) / 9000) }, () => mk(w, h));
    },
    frame(ctx, _t, dt, w, h) {
      ctx.clearRect(0, 0, w, h);
      for (const b of beads) {
        b.slide -= dt;
        if (b.slide < 0 && b.v === 0) b.v = rnd(40, 160) * (b.r / 4);
        if (b.v > 0) {
          b.y += b.v * dt;
          b.x += rnd(-8, 8) * dt;
          b.v *= Math.pow(0.55, dt);
          b.trail.push([b.x, b.y]);
          if (b.trail.length > 28) b.trail.shift();
          if (b.v < 6) { b.v = 0; b.slide = rnd(2, 8); }
        } else if (b.trail.length) b.trail.shift();
        if (b.y > h + 20) Object.assign(b, mk(w, h), { y: -10 });
        if (b.trail.length > 1) {
          ctx.strokeStyle = "rgba(255,255,255,.07)";
          ctx.lineWidth = Math.max(1, b.r * 0.5);
          ctx.beginPath();
          b.trail.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
          ctx.stroke();
        }
        const g = ctx.createRadialGradient(b.x - b.r * 0.3, b.y - b.r * 0.35, b.r * 0.1, b.x, b.y, b.r);
        g.addColorStop(0, "rgba(255,255,255,.34)");
        g.addColorStop(0.55, "rgba(255,255,255,.05)");
        g.addColorStop(1, "rgba(255,255,255,.2)");
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.arc(b.x, b.y, b.r, 0, 6.283);
        ctx.fill();
        ctx.fillStyle = "rgba(255,255,255,.85)";
        ctx.fillRect(b.x - b.r * 0.45, b.y - b.r * 0.5, Math.max(1, b.r * 0.28), Math.max(1, b.r * 0.28));
      }
    },
  };
}

const SCENES: Record<LiveKind, () => Scene> = { rain, halftone, aurora, glass };

/** Live wallpaper: a poster layer plus an optional 60 fps canvas shader. Pauses off-screen and when the tab is hidden. */
export const WallpaperLayer = memo(function WallpaperLayer({ id, palette, quality = 1 }: { id: string; palette: Palette; quality?: number }) {
  const wp = WP_BY_ID[id];
  const cv = useRef<HTMLCanvasElement>(null);
  const pal = useRef(palette);
  pal.current = palette;
  const kind = wp?.live;

  useEffect(() => {
    const canvas = cv.current;
    if (!canvas || !kind) return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const ctx = canvas.getContext("2d")!;
    const scene = SCENES[kind]();
    const scale = kind === "aurora" ? 0.5 : 1;
    let w = 0, h = 0, raf = 0, last = performance.now(), t0 = last, visible = true;
    const fit = () => {
      const r = canvas.parentElement!.getBoundingClientRect();
      const lw = canvas.parentElement!.clientWidth || r.width, lh = canvas.parentElement!.clientHeight || r.height;
      const q = Math.min(quality, 1.5) * scale;
      w = Math.round(lw * q); h = Math.round(lh * q);
      canvas.width = w; canvas.height = h;
      scene.resize?.(w, h);
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(canvas.parentElement!);
    const io = new IntersectionObserver(([e]) => { visible = e.isIntersecting; });
    io.observe(canvas);
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      if (!visible || document.hidden) { last = now; return; }
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      scene.frame(ctx, (now - t0) / 1000, dt, w, h, pal.current);
    };
    raf = requestAnimationFrame(loop);
    return () => { cancelAnimationFrame(raf); ro.disconnect(); io.disconnect(); };
  }, [kind, quality]);

  if (!wp) return null;
  return (
    <div className="absolute inset-0 overflow-hidden bg-[#05060a]" aria-hidden>
      {wp.img ? (
        <img src={wp.img} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover" />
      ) : (
        <div className="absolute inset-0" style={{ background: wp.css }} />
      )}
      {wp.video && <video src={wp.video} autoPlay loop muted playsInline className="absolute inset-0 h-full w-full object-cover" />}
      {kind === "glass" && <div className="absolute inset-0 backdrop-blur-[1.5px]" />}
      {kind && <canvas ref={cv} className="absolute inset-0 h-full w-full" style={kind === "aurora" ? { filter: "blur(6px) saturate(1.3)" } : undefined} />}
      {kind === "rain" && <div className="absolute inset-0" style={{ background: "radial-gradient(120% 90% at 50% 0%, transparent 55%, rgba(0,0,0,.45))" }} />}
    </div>
  );
});
