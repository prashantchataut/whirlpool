import { memo, useEffect, useRef } from "react";
import { WP_BY_ID, type LiveKind, type Palette } from "./data";

type Ctx2 = CanvasRenderingContext2D;
interface Scene {
  frame: (ctx: Ctx2, t: number, dt: number, w: number, h: number, pal: Palette) => void;
  resize?: (w: number, h: number) => void;
}
const rnd = (a: number, b: number) => a + Math.random() * (b - a);
const rgba = (c: number[], a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;
const mix = (c: number[], to: number[], k: number) => c.map((v, i) => Math.round(v + (to[i] - v) * k));

/** Sakura Serenity: a few dozen petals, a slow breeze, nothing else. */
function petals(): Scene {
  type P = { x: number; y: number; r: number; rot: number; spin: number; vy: number; amp: number; ph: number; flip: number; a: number };
  let ps: P[] = [];
  const mk = (w: number, h: number, anywhere: boolean): P => ({
    x: rnd(-0.1 * w, w), y: anywhere ? rnd(0, h) : rnd(-60, -8), r: rnd(3.4, 7.2), rot: rnd(0, 6.28), spin: rnd(-0.9, 0.9),
    vy: rnd(20, 44), amp: rnd(10, 34), ph: rnd(0, 6.28), flip: rnd(0, 6.28), a: rnd(0.5, 0.9),
  });
  return {
    resize(w, h) {
      ps = Array.from({ length: Math.max(14, Math.round((w * h) / 42000)) }, () => mk(w, h, true));
    },
    frame(ctx, t, dt, w, h, pal) {
      ctx.clearRect(0, 0, w, h);
      const wind = 16 + 12 * Math.sin(t * 0.22) + 7 * Math.sin(t * 0.61 + 1);
      const c = mix(pal.accent, [255, 236, 240], 0.35);
      const edge = mix(pal.accent, [235, 150, 175], 0.35);
      for (const p of ps) {
        p.y += p.vy * dt;
        p.x += (wind + Math.sin(t * 0.8 + p.ph) * p.amp * 0.5) * dt;
        p.rot += p.spin * dt;
        p.flip += dt * 1.6;
        if (p.y > h + 12 || p.x > w + 20) Object.assign(p, mk(w, h, false), { x: rnd(-0.2 * w, w * 0.9) });
        const sx = 0.35 + 0.65 * Math.abs(Math.cos(p.flip));
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rot);
        ctx.scale(1, sx);
        const g = ctx.createRadialGradient(-p.r * 0.2, -p.r * 0.2, 0, 0, 0, p.r * 1.1);
        g.addColorStop(0, rgba(c, p.a));
        g.addColorStop(1, rgba(edge, p.a * 0.85));
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.moveTo(-p.r, 0);
        ctx.bezierCurveTo(-p.r * 0.7, -p.r * 0.95, p.r * 0.7, -p.r * 0.95, p.r, 0);
        ctx.bezierCurveTo(p.r * 0.7, p.r * 0.7, -p.r * 0.7, p.r * 0.7, -p.r, 0);
        ctx.fill();
        ctx.restore();
      }
    },
  };
}

/** Shinkai Twilight: quiet twinkle in the upper sky and an occasional soft comet. */
function stars(): Scene {
  let ss: { x: number; y: number; r: number; ph: number; sp: number }[] = [];
  let next = 3.5;
  let comet: { x: number; y: number; vx: number; vy: number; life: number; max: number } | null = null;
  return {
    resize(w, h) {
      ss = Array.from({ length: Math.round((w * h) / 6500) }, () => ({ x: rnd(0, w), y: rnd(0, h * 0.62), r: rnd(0.5, 1.5), ph: rnd(0, 6.28), sp: rnd(0.5, 1.6) }));
    },
    frame(ctx, t, dt, w, h, pal) {
      ctx.clearRect(0, 0, w, h);
      for (const s of ss) {
        const a = 0.08 + 0.5 * Math.pow(0.5 + 0.5 * Math.sin(t * s.sp + s.ph), 3);
        ctx.fillStyle = `rgba(255,255,255,${a})`;
        ctx.fillRect(s.x, s.y, s.r, s.r);
      }
      if (!comet && t > next) {
        const sp = rnd(w * 0.5, w * 0.62);
        comet = { x: rnd(w * 0.45, w * 0.95), y: rnd(h * 0.04, h * 0.2), vx: -sp, vy: sp * rnd(0.22, 0.32), life: 0, max: 1.9 };
        next = t + rnd(11, 19);
      }
      if (comet) {
        comet.life += dt;
        comet.x += comet.vx * dt;
        comet.y += comet.vy * dt;
        const k = comet.life / comet.max;
        const fade = k < 0.15 ? k / 0.15 : Math.max(0, 1 - (k - 0.15) / 0.85);
        const len = 190;
        const m = Math.hypot(comet.vx, comet.vy);
        const tx = comet.x - (comet.vx / m) * len, ty = comet.y - (comet.vy / m) * len;
        const g = ctx.createLinearGradient(comet.x, comet.y, tx, ty);
        g.addColorStop(0, rgba([255, 255, 255], 0.85 * fade));
        g.addColorStop(0.25, rgba(pal.glow, 0.35 * fade));
        g.addColorStop(1, rgba(pal.glow, 0));
        ctx.strokeStyle = g;
        ctx.lineWidth = 1.8;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(comet.x, comet.y);
        ctx.lineTo(tx, ty);
        ctx.stroke();
        const h2 = ctx.createRadialGradient(comet.x, comet.y, 0, comet.x, comet.y, 9);
        h2.addColorStop(0, rgba([255, 255, 255], 0.9 * fade));
        h2.addColorStop(1, rgba([255, 255, 255], 0));
        ctx.fillStyle = h2;
        ctx.fillRect(comet.x - 9, comet.y - 9, 18, 18);
        if (comet.life > comet.max || comet.x < -40) comet = null;
      }
    },
  };
}

/** Ghibli Summer Meadow: a slow band of light crossing the hills and seeds rising on the breeze. */
function meadow(): Scene {
  let seeds: { x: number; y: number; r: number; v: number; ph: number; a: number }[] = [];
  const mk = (w: number, h: number, anywhere: boolean) => ({ x: rnd(0, w), y: anywhere ? rnd(h * 0.3, h) : h + 10, r: rnd(1.2, 3.2), v: rnd(10, 26), ph: rnd(0, 6.28), a: rnd(0.35, 0.8) });
  return {
    resize(w, h) {
      seeds = Array.from({ length: Math.max(12, Math.round((w * h) / 52000)) }, () => mk(w, h, true));
    },
    frame(ctx, t, dt, w, h) {
      ctx.clearRect(0, 0, w, h);
      ctx.globalCompositeOperation = "lighter";
      const period = 16;
      const u = ((t % period) / period) * 1.7 - 0.35;
      const cx = u * w;
      const g = ctx.createLinearGradient(cx - w * 0.28, 0, cx + w * 0.28, 0);
      g.addColorStop(0, "rgba(255,255,230,0)");
      g.addColorStop(0.5, "rgba(255,255,226,0.075)");
      g.addColorStop(1, "rgba(255,255,230,0)");
      ctx.fillStyle = g;
      ctx.fillRect(0, h * 0.5, w, h * 0.5);
      for (const s of seeds) {
        s.y -= s.v * dt;
        s.x += (9 + Math.sin(t * 0.7 + s.ph) * 14) * dt;
        if (s.y < -10 || s.x > w + 10) Object.assign(s, mk(w, h, false));
        const tw = 0.6 + 0.4 * Math.sin(t * 1.4 + s.ph);
        const gr = ctx.createRadialGradient(s.x, s.y, 0, s.x, s.y, s.r * 4);
        gr.addColorStop(0, `rgba(255,252,228,${s.a * tw})`);
        gr.addColorStop(1, "rgba(255,252,228,0)");
        ctx.fillStyle = gr;
        ctx.fillRect(s.x - s.r * 4, s.y - s.r * 4, s.r * 8, s.r * 8);
      }
      ctx.globalCompositeOperation = "source-over";
    },
  };
}

const SCENES: Record<LiveKind, () => Scene> = { petals, stars, meadow };

/**
 * Live wallpaper: a poster plus an optional canvas layer.
 * The loop is stopped completely (no requestAnimationFrame wakeups) when `paused` (Eco Mode), when the tab is
 * hidden, when the canvas is off-screen, and under reduced motion.
 */
export const WallpaperLayer = memo(function WallpaperLayer({ id, palette, quality = 1, paused = false }: { id: string; palette: Palette; quality?: number; paused?: boolean }) {
  const wp = WP_BY_ID[id];
  const cv = useRef<HTMLCanvasElement>(null);
  const pal = useRef(palette);
  pal.current = palette;
  const kind = wp?.live;

  useEffect(() => {
    const canvas = cv.current;
    if (!canvas || !kind) return;
    const ctx = canvas.getContext("2d")!;
    if (paused || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      return;
    }
    const scene = SCENES[kind]();
    let w = 0, h = 0, raf = 0, last = performance.now(), t0 = last, onScreen = true, running = false;
    const fit = () => {
      const el = canvas.parentElement!;
      const q = Math.min(quality, 1.5);
      w = Math.round((el.clientWidth || el.getBoundingClientRect().width) * q);
      h = Math.round((el.clientHeight || el.getBoundingClientRect().height) * q);
      canvas.width = w;
      canvas.height = h;
      scene.resize?.(w, h);
    };
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      scene.frame(ctx, (now - t0) / 1000, dt, w, h, pal.current);
    };
    const sync = () => {
      const want = onScreen && !document.hidden;
      if (want && !running) {
        running = true;
        last = performance.now();
        raf = requestAnimationFrame(loop);
      } else if (!want && running) {
        running = false;
        cancelAnimationFrame(raf);
      }
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(canvas.parentElement!);
    const io = new IntersectionObserver(([e]) => {
      onScreen = e.isIntersecting;
      sync();
    });
    io.observe(canvas);
    document.addEventListener("visibilitychange", sync);
    sync();
    return () => {
      running = false;
      cancelAnimationFrame(raf);
      ro.disconnect();
      io.disconnect();
      document.removeEventListener("visibilitychange", sync);
    };
  }, [kind, quality, paused]);

  if (!wp) return null;
  return (
    <div className="absolute inset-0 overflow-hidden bg-[#0b0c10]" aria-hidden>
      {wp.img ? (
        <img src={wp.img} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover" />
      ) : (
        <div className="absolute inset-0" style={{ background: wp.css }} />
      )}
      {wp.video && !paused && <video src={wp.video} autoPlay loop muted playsInline className="absolute inset-0 h-full w-full object-cover" />}
      {kind && <canvas ref={cv} className="absolute inset-0 h-full w-full" />}
    </div>
  );
});
