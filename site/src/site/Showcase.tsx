import { useEffect, useRef, useState } from "react";
import { Desktop } from "../os/Desktop";
import { WP_BY_ID } from "../os/data";
import { useWallpaperPalette } from "../os/palette";
import { ScaledStage } from "../os/Stage";
import { OSProvider, useOS } from "../os/store";
import { cx } from "../os/ui";
import { EngineDemo, PreviewDemo, QuickSettingsDemo, VaultCarousel } from "./demos";
import { FILES, RELEASE_URL, REPO, SUMS, SUMS_URL, VERSION } from "./release";
import { GlassCard, Ico, Reveal } from "./shared";
import cap01 from "../assets/captures/01-desktop.jpg";
import cap02 from "../assets/captures/01b-desktop-apps.jpg";
import cap03 from "../assets/captures/04-quick-settings.jpg";
import cap04 from "../assets/captures/08-settings.jpg";
import cap05 from "../assets/captures/02-volume-pill.jpg";
import cap06 from "../assets/captures/03-start-grid.jpg";
import cap07 from "../assets/captures/05-command-palette.jpg";

const CAPTURES = [
  { id: "desktop", tab: "Desktop", src: cap01, text: "Dock and menu bar over the desktop. The Windows taskbar is hidden." },
  { id: "apps", tab: "In use", src: cap02, text: "With windows open: Explorer and a text file." },
  { id: "quick", tab: "Quick settings", src: cap03, text: "Quick settings in the shipping build, 320 px wide, 48 px tiles." },
  { id: "volume", tab: "Volume", src: cap05, text: "Volume pill. The Windows flyout stays closed." },
  { id: "start", tab: "Start grid", src: cap06, text: "Start grid. Type to filter, arrows to move." },
  { id: "palette", tab: "Ctrl+K", src: cap07, text: "Command palette: apps, files, windows, settings." },
  { id: "settings", tab: "Settings", src: cap04, text: "Settings in the shipping build." },
];

const HERO_TABS = [
  { id: "gotham", label: "Gotham Noir", wp: "live-gotham" },
  { id: "verse", label: "Spider-Verse", wp: "live-verse" },
  { id: "aurora", label: "Aurora Live", wp: "live-aurora" },
  { id: "settings", label: "Whirlpool Settings", wp: "" },
] as const;

function Nav() {
  return (
    <header className="fixed inset-x-0 top-0 z-50 border-b border-white/[0.07] bg-[#07080c]/70 backdrop-blur-xl">
      <div className="mx-auto flex h-14 max-w-[1240px] items-center justify-between px-5">
        <a href="#top" className="font-display text-[17px] font-extrabold tracking-tight">Whirlpool</a>
        <nav aria-label="Sections" className="hidden items-center gap-7 text-[13.5px] text-white/60 md:flex">
          {[["Features", "#features"], ["Vault", "#vault"], ["Captures", "#captures"], ["Changes", "#changes"], ["Download", "#download"]].map(([l, h]) => (
            <a key={h} href={h} className="transition-colors hover:text-white">{l}</a>
          ))}
          <a href={REPO} className="transition-colors hover:text-white">GitHub</a>
        </nav>
        <a href="#/workspace" className="flex h-9 items-center gap-1.5 rounded-full px-4 text-[13px] font-semibold text-[var(--wp-on-accent)] transition-[filter,transform] duration-300 hover:brightness-110 active:scale-[.97]" style={{ background: "rgb(var(--wp-accent-rgb))" }}>
          Launch workspace <Ico n="arrowR" size={14} sw={2.2} />
        </a>
      </div>
    </header>
  );
}

function Switcher({ onWp }: { onWp: (id: string) => void }) {
  const { s, a } = useOS();
  const [tab, setTab] = useState<(typeof HERO_TABS)[number]["id"]>("gotham");
  const pick = (t: (typeof HERO_TABS)[number]) => {
    setTab(t.id);
    const st = s.windows.find((w) => w.app === "settings");
    if (t.id === "settings") {
      a.toggleQs(false);
      a.open("settings", "personalization");
    } else {
      if (st) a.close(st.id);
      onWp(t.wp);
      a.set({ qsOpen: true, qsPage: "main" });
    }
  };
  return (
    <div className="mx-auto mt-6 flex w-fit max-w-full flex-wrap justify-center gap-1 rounded-full border border-white/10 bg-white/[0.04] p-1 backdrop-blur-md" role="tablist" aria-label="Preview theme">
      {HERO_TABS.map((t) => (
        <button key={t.id} role="tab" aria-selected={tab === t.id} onClick={() => pick(t)} className={cx("h-10 rounded-full px-5 text-[13.5px] font-medium transition-[background-color,color,transform] duration-300 active:scale-[.97]", tab === t.id ? "text-[var(--wp-on-accent)]" : "text-white/65 hover:text-white")} style={tab === t.id ? { background: "rgb(var(--wp-accent-rgb))", boxShadow: "0 6px 24px -6px rgba(var(--wp-accent-rgb),.7)" } : undefined}>
          {t.label}
        </button>
      ))}
    </div>
  );
}

function Hero({ wp, setWp }: { wp: string; setWp: (id: string) => void }) {
  return (
    <section id="top" className="relative px-5 pt-32 text-center">
      <p className="reveal in mx-auto inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.04] px-3 py-1 font-mono text-[11.5px] tracking-wide text-white/60">
        <span className="h-1.5 w-1.5 rounded-full" style={{ background: "rgb(var(--wp-accent-rgb))", boxShadow: "0 0 10px rgb(var(--wp-accent-rgb))" }} />
        v{VERSION} · Windows 10 and 11 · x64 and ARM64
      </p>
      <h1 className="mx-auto mt-6 max-w-[860px] font-display text-[clamp(2.6rem,6.6vw,5.4rem)] font-extrabold leading-[0.98] tracking-[-0.04em]">
        The taskbar, rebuilt <span className="bg-clip-text text-transparent" style={{ backgroundImage: "linear-gradient(100deg, #fff 10%, rgb(var(--wp-accent-rgb)) 60%, rgb(var(--wp-glow-rgb)))" }}>as a dock.</span>
      </h1>
      <p className="mx-auto mt-6 max-w-[600px] text-[17px] leading-relaxed text-white/60">
        Dock, menu bar and island in one native Rust program. Quick settings that take their colour from your wallpaper. Quit it and the taskbar is back.
      </p>
      <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
        <a href="#/workspace" className="flex h-12 items-center gap-2 rounded-full px-6 text-[15px] font-semibold text-[var(--wp-on-accent)] transition-[filter,transform] duration-300 hover:brightness-110 active:scale-[.97]" style={{ background: "rgb(var(--wp-accent-rgb))", boxShadow: "0 10px 40px -10px rgba(var(--wp-accent-rgb),.8), inset 0 1px 0 rgba(255,255,255,.45)" }}>
          Launch Live Workspace <Ico n="arrowR" size={16} sw={2.2} />
        </a>
        <a href={FILES[0].url} className="flex h-12 items-center gap-2.5 rounded-full border border-white/12 bg-white/[0.04] pl-5 pr-3 text-[15px] font-medium transition-colors hover:bg-white/[0.09]">
          <Ico n="download" size={16} /> Download Latest Release
          <span className="rounded-full bg-white/10 px-2 py-0.5 font-mono text-[11px] text-white/70">{VERSION}</span>
        </a>
      </div>

      <OSProvider embedded wallpaper={wp} qsOpen>
        <div className="relative mx-auto mt-14 max-w-[1180px]">
          <div aria-hidden className="pointer-events-none absolute -inset-x-24 -inset-y-16 -z-10 opacity-80" style={{ background: "radial-gradient(55% 60% at 50% 55%, rgba(var(--wp-glow-rgb),.34), transparent 70%), radial-gradient(40% 40% at 20% 30%, rgba(var(--wp-accent-rgb),.16), transparent 70%)", transition: "opacity .6s" }} />
          <div className="rounded-[26px] border border-white/[0.12] bg-gradient-to-b from-[#1a1c24] to-[#0b0c11] p-[9px] shadow-[0_60px_140px_-40px_rgba(0,0,0,.95),inset_0_1px_0_rgba(255,255,255,.18)]">
            <div className="relative overflow-hidden rounded-[18px] ring-1 ring-black">
              <ScaledStage><Desktop /></ScaledStage>
              <div aria-hidden className="pointer-events-none absolute inset-0 rounded-[18px]" style={{ boxShadow: "inset 0 1px 0 rgba(255,255,255,.14)" }} />
            </div>
          </div>
          <div aria-hidden className="mx-auto h-3 w-[26%] rounded-b-2xl bg-gradient-to-b from-[#1b1d25] to-[#0a0b0f]" />
        </div>
        <Switcher onWp={setWp} />
        <p className="mx-auto mt-4 max-w-[520px] text-[12.5px] leading-relaxed text-white/40">
          A live browser simulation of the shell. Open quick settings, switch the Wi-Fi network, hover the dock and close a window from its preview.
        </p>
      </OSProvider>
    </section>
  );
}

function Specs() {
  const items = [["24 MB", "idle memory"], ["0% CPU", "while the dock sleeps"], ["x64 · ARM64", "native, no web view"], ["Rust", "Win32 + DirectComposition"]];
  return (
    <Reveal className="mx-auto mt-28 max-w-[1100px] px-5">
      <dl className="grid grid-cols-2 divide-white/[0.08] border-y border-white/[0.08] md:grid-cols-4 md:divide-x">
        {items.map(([k, v]) => (
          <div key={k} className="px-4 py-6 text-center md:text-left">
            <dt className="font-mono text-[20px] font-medium tracking-tight">{k}</dt>
            <dd className="mt-1 text-[12.5px] text-white/50">{v}</dd>
          </div>
        ))}
      </dl>
    </Reveal>
  );
}

function Bento({ wp, setWp }: { wp: string; setWp: (id: string) => void }) {
  return (
    <section id="features" className="mx-auto mt-28 max-w-[1240px] scroll-mt-20 px-5">
      <Reveal>
        <p className="font-mono text-[12px] uppercase tracking-[0.14em] text-white/45">What changed</p>
        <h2 className="mt-3 max-w-[720px] font-display text-[clamp(2rem,4.4vw,3.4rem)] font-extrabold leading-[1.02] tracking-[-0.035em]">Small controls, done properly.</h2>
      </Reveal>
      <div className="mt-10 grid gap-4 md:grid-cols-6">
        <Reveal className="md:col-span-4 md:row-span-2">
          <GlassCard className="h-full" inner="flex flex-col gap-6 md:flex-row">
            <div className="md:w-[40%]">
              <h3 className="font-display text-[24px] font-bold tracking-tight">Chameleon quick settings</h3>
              <p className="mt-2 text-[14.5px] leading-relaxed text-white/60">The panel reads your wallpaper and tints its glass, tiles and sliders to match, with text contrast clamped so it stays legible.</p>
              <ul className="mt-5 space-y-3 text-[13.5px] text-white/70">
                <li className="flex gap-2.5"><Ico n="wifi" size={16} className="mt-0.5 shrink-0 text-white/45" /><span><b className="font-medium text-white">Wi-Fi and Bluetooth, inline.</b> The tile toggles the radio. The chevron slides a network or device picker into the same panel.</span></li>
                <li className="flex gap-2.5"><Ico n="sun" size={16} className="mt-0.5 shrink-0 text-white/45" /><span><b className="font-medium text-white">Liquid-glass sliders.</b> Brightness and volume with a bead that swells under your finger.</span></li>
              </ul>
              <p className="mt-5 text-[12.5px] text-white/40">Try it: open the chevron on Wi-Fi or Bluetooth.</p>
            </div>
            <div className="min-w-0 flex-1"><QuickSettingsDemo /></div>
          </GlassCard>
        </Reveal>
        <Reveal className="h-full md:col-span-2" delay={80}>
          <GlassCard className="h-full">
            <h3 className="font-display text-[19px] font-bold tracking-tight">Close from the preview</h3>
            <p className="mb-4 mt-1.5 text-[13.5px] leading-relaxed text-white/60">Every open window of an app, side by side. Hit × or middle-click. Focus stays put.</p>
            <PreviewDemo />
          </GlassCard>
        </Reveal>
        <Reveal className="h-full md:col-span-2" delay={140}>
          <GlassCard className="h-full">
            <h3 className="font-display text-[19px] font-bold tracking-tight">Settings with a live monitor</h3>
            <p className="mb-4 mt-1.5 text-[13.5px] leading-relaxed text-white/60">Glow Edge is the default charging effect. Aurora is the second.</p>
            <EngineDemo />
          </GlassCard>
        </Reveal>
        <Reveal className="md:col-span-6" delay={80}>
          <GlassCard>
            <div id="vault" className="scroll-mt-24" />
            <div className="mb-5 flex flex-wrap items-end justify-between gap-3">
              <div>
                <h3 className="font-display text-[24px] font-bold tracking-tight">Wallpaper vault</h3>
                <p className="mt-1.5 max-w-[560px] text-[14px] leading-relaxed text-white/60">Twelve wallpapers, four of them live: rain and lightning, halftone embers, aurora, and glass rain. Pictures are original artwork; the live layers are 60 fps canvas shaders that pause off-screen.</p>
              </div>
              <span className="font-mono text-[12px] text-white/40">{WP_BY_ID[wp]?.name}</span>
            </div>
            <VaultCarousel current={wp} onPick={setWp} />
          </GlassCard>
        </Reveal>
      </div>
    </section>
  );
}

function Captures() {
  const [id, setId] = useState(CAPTURES[2].id);
  const cur = CAPTURES.find((c) => c.id === id)!;
  return (
    <section id="captures" className="mx-auto mt-28 max-w-[1240px] scroll-mt-20 px-5">
      <Reveal>
        <p className="font-mono text-[12px] uppercase tracking-[0.14em] text-white/45">The real program</p>
        <h2 className="mt-3 max-w-[720px] font-display text-[clamp(2rem,4.4vw,3.4rem)] font-extrabold leading-[1.02] tracking-[-0.035em]">Captured on Windows, not drawn.</h2>
        <p className="mt-3 max-w-[560px] text-[14.5px] text-white/55">These frames are 1920×1080 captures of the shipping build from a Windows runner. The workspace above is a browser simulation of the same ideas.</p>
      </Reveal>
      <Reveal className="mt-8" delay={80}>
        <div className="mb-4 flex flex-wrap gap-1.5" role="tablist" aria-label="Captures">
          {CAPTURES.map((c) => (
            <button key={c.id} role="tab" aria-selected={id === c.id} onClick={() => setId(c.id)} className={cx("h-9 rounded-full px-4 text-[13px] font-medium transition-colors", id === c.id ? "bg-white text-black" : "bg-white/[0.06] text-white/65 hover:bg-white/10 hover:text-white")}>{c.tab}</button>
          ))}
        </div>
        <div className="overflow-hidden rounded-[22px] border border-white/10 bg-[#0b0c11] p-2 shadow-[0_50px_120px_-40px_rgba(0,0,0,.9)]">
          <img key={cur.id} src={cur.src} alt={cur.text} className="flyout-in aspect-video w-full rounded-2xl object-cover" />
        </div>
        <p className="mt-3 text-[13px] text-white/50">{cur.text}</p>
      </Reveal>
    </section>
  );
}

function Changes() {
  const rows = [
    ["quick-settings", "Wi-Fi and Bluetooth switch inline", "The tile toggles the radio, the chevron opens a picker in the same panel. Saved networks reconnect without a password."],
    ["taskbar", "Close any window from its preview", "× on every card, or middle-click. The window in front keeps focus while you clear the rest."],
    ["charging", "Glow Edge is the default", "Surge and the second preset are removed. Aurora is the second option; Pulse Halo and Prism Silk are quieter alternatives."],
    ["settings", "Redesigned settings", "Search, seven sections, a live preview monitor, 52 px rows, one list of wallpapers."],
    ["sliders", "Liquid-glass sliders", "Brightness and volume share one control that follows the wallpaper accent."],
  ];
  return (
    <section id="changes" className="mx-auto mt-28 max-w-[1100px] scroll-mt-20 px-5">
      <Reveal>
        <p className="font-mono text-[12px] uppercase tracking-[0.14em] text-white/45">In this redesign</p>
        <h2 className="mt-3 font-display text-[clamp(2rem,4vw,3rem)] font-extrabold leading-[1.02] tracking-[-0.035em]">Changelog highlights</h2>
      </Reveal>
      <div className="mt-8 divide-y divide-white/[0.08] border-y border-white/[0.08]">
        {rows.map(([tag, t, d], i) => (
          <Reveal key={tag} delay={i * 50}>
            <div className="grid gap-2 py-5 md:grid-cols-[160px_1fr_1.4fr] md:gap-6">
              <span className="font-mono text-[12px] text-[rgb(var(--wp-accent-rgb))]">{tag}</span>
              <span className="text-[15px] font-semibold">{t}</span>
              <span className="text-[13.5px] leading-relaxed text-white/55">{d}</span>
            </div>
          </Reveal>
        ))}
      </div>
    </section>
  );
}

function Download() {
  return (
    <section id="download" className="mx-auto mt-28 max-w-[1100px] scroll-mt-20 px-5">
      <Reveal>
        <GlassCard className="!p-8 md:!p-10">
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div>
              <p className="font-mono text-[12px] uppercase tracking-[0.14em] text-white/45">Pre-release</p>
              <h2 className="mt-2 font-display text-[clamp(1.8rem,3.6vw,2.6rem)] font-extrabold tracking-[-0.03em]">Whirlpool {VERSION}</h2>
              <p className="mt-2 max-w-[520px] text-[14px] text-white/55">Installers and portable zips for Windows 10 and 11. Each file lists its SHA-256 so you can check it before running.</p>
            </div>
            <a href={RELEASE_URL} className="text-[13px] text-white/60 underline decoration-white/20 underline-offset-4 hover:text-white">Release notes</a>
          </div>
          <ul className="mt-8 grid gap-3 md:grid-cols-2">
            {FILES.map((f) => (
              <li key={f.name}>
                <a href={f.url} className="group flex items-center gap-4 rounded-2xl border border-white/[0.08] bg-white/[0.03] p-4 transition-colors hover:bg-white/[0.07]">
                  <span className="flex h-11 w-11 items-center justify-center rounded-xl bg-white/[0.07]"><Ico n="download" size={18} /></span>
                  <span className="min-w-0 flex-1">
                    <span className="block text-[14px] font-semibold">{f.kind} · {f.arch}</span>
                    <span className="block truncate font-mono text-[11.5px] text-white/45">{f.name}</span>
                    <span className="block truncate font-mono text-[10.5px] text-white/30" title={SUMS[f.name]}>sha256 {SUMS[f.name].slice(0, 20)}…</span>
                  </span>
                  <Ico n="arrowR" size={16} className="text-white/35 transition-transform duration-300 group-hover:translate-x-0.5 group-hover:text-white" />
                </a>
              </li>
            ))}
          </ul>
          <a href={SUMS_URL} className="mt-5 inline-block text-[12.5px] text-white/50 underline decoration-white/20 underline-offset-4 hover:text-white">SHA256SUMS.txt</a>
        </GlassCard>
      </Reveal>
    </section>
  );
}

function Footer() {
  return (
    <footer className="mx-auto mt-28 max-w-[1240px] border-t border-white/[0.08] px-5 pb-12 pt-8">
      <div className="flex flex-wrap items-center justify-between gap-4 text-[13px] text-white/50">
        <span className="font-display text-[15px] font-extrabold text-white">Whirlpool</span>
        <nav className="flex gap-6" aria-label="Footer">
          <a className="hover:text-white" href={REPO}>GitHub</a>
          <a className="hover:text-white" href={RELEASE_URL}>Releases</a>
          <a className="hover:text-white" href="#/workspace">Workspace</a>
        </nav>
      </div>
      <p className="mt-6 max-w-[760px] text-[12px] leading-relaxed text-white/35">
        Wallpapers in the simulation are original generated artwork inspired by noir and comic-print city scenes. Captures show the real Windows build. Whirlpool is not affiliated with any film or comic franchise.
      </p>
    </footer>
  );
}

export function Showcase() {
  const [wp, setWp] = useState("live-gotham");
  const root = useRef<HTMLDivElement>(null);
  useWallpaperPalette(wp, root, { primary: true });
  useEffect(() => { window.scrollTo(0, 0); }, []);
  return (
    <div ref={root} className="wp-root relative min-h-full overflow-x-clip bg-[#07080c] pb-8">
      <Nav />
      <main>
        <Hero wp={wp} setWp={setWp} />
        <Specs />
        <Bento wp={wp} setWp={setWp} />
        <Captures />
        <Changes />
        <Download />
      </main>
      <Footer />
    </div>
  );
}
