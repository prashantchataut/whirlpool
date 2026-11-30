import { useEffect, useRef, useState, type ReactNode } from "react";
import { Desktop } from "../os/Desktop";
import { EFFECTS } from "../os/data";
import { ScaledStage } from "../os/Stage";
import { OSProvider, useOS } from "../os/store";
import { cx } from "../os/ui";
import { IslandDemo, PreviewDemo, QuickSettingsDemo, ThemeChips } from "./demos";
import { CAPTURES_URL, EXE_URL, FILES, META, RELEASE_URL, REPO, SUMS_URL, VERSION } from "./release";
import { Card, Ico, Reveal } from "./shared";

const H = "text-slate-50 [text-wrap:balance]";
const MONO = "font-mono tabular-nums";

function Nav() {
  const links = [["Interactive Preview", "#preview"], ["Dynamic Island", "#island"], ["Themes", "#themes"], ["Changelog", "#changelog"]];
  return (
    <header className="fixed inset-x-0 top-0 z-50 h-14 border-b border-white/[0.07] bg-[#090a0f]/80 backdrop-blur-xl">
      <div className="mx-auto flex h-full max-w-[1200px] items-center justify-between gap-4 px-5">
        <a href="#top" className="flex items-center gap-2.5">
          <span className="text-[16px] font-semibold tracking-[-0.03em] text-slate-50">Whirlpool</span>
          <span className={cx(MONO, "rounded-full border border-white/[0.09] px-2 py-0.5 text-[11px] leading-4 text-slate-400")}>v{VERSION}</span>
        </a>
        <nav aria-label="Sections" className="hidden items-center gap-7 text-[13px] text-slate-400 lg:flex">
          {links.map(([l, h]) => (
            <a key={h} href={h} className="transition-colors hover:text-slate-50">{l}</a>
          ))}
        </nav>
        <div className="flex items-center gap-2">
          <a href="#/workspace" className="hidden h-9 items-center rounded-full px-3.5 text-[13px] font-medium text-slate-300 transition-colors hover:text-slate-50 sm:flex">Open Web Workspace</a>
          <a href={EXE_URL} className="flex h-9 items-center rounded-full bg-white px-4 text-[13px] font-medium text-zinc-950 transition-colors hover:bg-zinc-200">Download .exe</a>
        </div>
      </div>
    </header>
  );
}

function Trigger({ icon, children, onClick, pressed }: { icon: string; children: ReactNode; onClick: () => void; pressed?: boolean }) {
  return (
    <button
      onClick={onClick}
      aria-pressed={pressed}
      className="flex h-9 items-center gap-2 rounded-full border border-white/[0.07] bg-white/[0.03] pl-3 pr-3.5 text-[13px] font-medium text-slate-200 transition-[background-color,transform] duration-200 hover:bg-white/[0.08] active:scale-[.97]"
    >
      <Ico n={icon} size={15} className="text-slate-400" />
      {children}
    </button>
  );
}

function Playground() {
  const { s, a } = useOS();
  const first = useRef(true);
  useEffect(() => {
    if (!first.current) return;
    first.current = false;
    const id = window.setTimeout(a.previewEffect, 1300);
    return () => clearTimeout(id);
  }, [a]);
  const effectName = EFFECTS.find((e) => e.id === s.effect)?.name ?? "Glow Edge";
  const pods = s.bt.connected.includes("airpods");
  const alt = s.wifi.connected === "Home_5G_Ultra" ? "Sakura_Studio_5G" : "Home_5G_Ultra";
  return (
    <>
      <div className="rounded-[20px] border border-white/[0.08] bg-[#12141c] p-1.5 shadow-[0_40px_100px_-40px_rgba(0,0,0,.9)]">
        <ScaledStage className="rounded-[14px] bg-black">
          <Desktop />
        </ScaledStage>
      </div>
      <div className="mt-5 flex flex-col items-center gap-3">
        <div className="flex flex-wrap justify-center gap-2" role="group" aria-label="Try the island">
          <Trigger icon="bolt" onClick={a.previewEffect}>Trigger charging ({effectName})</Trigger>
          <Trigger icon={pods ? "x" : "earbuds"} onClick={() => a.btToggle("airpods")}>{pods ? "Disconnect" : "Connect"} AirPods Pro</Trigger>
          <Trigger icon="wifi" onClick={() => a.wifiConnect(alt)}>Switch Wi-Fi</Trigger>
        </div>
        <div id="themes" className="flex scroll-mt-24 flex-wrap items-center justify-center gap-x-3 gap-y-2">
          <span className="font-mono text-[11.5px] uppercase tracking-[0.1em] text-slate-500">Theme</span>
          <ThemeChips className="justify-center" />
        </div>
        <div className="flex items-center gap-3">
          <span className="font-mono text-[11.5px] uppercase tracking-[0.1em] text-slate-500">Effect</span>
          <div role="radiogroup" aria-label="Charging effect" className="flex rounded-full border border-white/[0.07] bg-white/[0.03] p-[3px]">
            {EFFECTS.filter((e) => e.id === "edge" || e.id === "aurora").map((e) => (
              <button key={e.id} role="radio" aria-checked={s.effect === e.id} onClick={() => a.setEffect(e.id)} className={cx("h-[30px] rounded-full px-3.5 text-[12.5px] font-medium transition-colors duration-200", s.effect === e.id ? "bg-white/[0.12] text-slate-50" : "text-slate-400 hover:text-slate-200")}>{e.name}</button>
            ))}
          </div>
        </div>
      </div>
    </>
  );
}

function Hero() {
  return (
    <section id="preview" className="scroll-mt-14 px-5 pb-8 pt-32 sm:pt-36">
      <div className="mx-auto max-w-[760px] text-center">
        <h1 className={cx(H, "text-[clamp(2.4rem,5.6vw,4.4rem)] font-semibold leading-[1.04] tracking-[-0.03em]")}>A calmer, smarter shell for your desktop.</h1>
        <p className="mx-auto mt-5 max-w-[560px] text-[17px] leading-7 text-slate-400 [text-wrap:pretty]">Whirlpool replaces the Windows taskbar with a dock, a menu bar and a Dynamic Island. Native Rust, no web view.</p>
        <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
          <a href={EXE_URL} className="flex h-11 items-center gap-2 rounded-full bg-white px-5 text-[14px] font-medium text-zinc-950 transition-colors hover:bg-zinc-200"><Ico n="download" size={16} /> Download for Windows (.exe)</a>
          <a href="#/workspace" className="flex h-11 items-center gap-2 rounded-full border border-white/[0.12] px-5 text-[14px] font-medium text-slate-100 transition-colors hover:bg-white/[0.06]">Try Live in Browser <Ico n="arrowR" size={15} /></a>
        </div>
        <p className={cx(MONO, "mt-4 text-[12px] text-slate-500")}>Windows 10 and 11 · x64 and ARM64 · pre-release {VERSION}</p>
      </div>
      <OSProvider embedded qsOpen windows="calm">
        <div className="mx-auto mt-12 max-w-[1120px]">
          <Playground />
          <p className="mt-5 text-center text-[12px] text-slate-500">This frame is a browser simulation of the shell. The Windows program is a separate native app.</p>
        </div>
      </OSProvider>
    </section>
  );
}

function FeatureCard({ title, text, children, foot }: { title: string; text: string; children: ReactNode; foot?: ReactNode }) {
  return (
    <Card className="flex flex-col p-5">
      <h3 className="text-[17px] font-semibold tracking-[-0.02em] text-slate-50">{title}</h3>
      <p className="mt-2 min-h-[72px] text-[14px] leading-6 text-slate-400 [text-wrap:pretty]">{text}</p>
      <div className="mt-4">{children}</div>
      {foot && <div className="mt-auto pt-4 text-[12.5px] text-slate-500">{foot}</div>}
    </Card>
  );
}

function Features() {
  return (
    <section id="island" className="mx-auto mt-24 max-w-[1240px] scroll-mt-20 px-5">
      <Reveal>
        <p className="font-mono text-[11.5px] uppercase tracking-[0.12em] text-slate-500">Features</p>
        <h2 className={cx(H, "mt-3 max-w-[640px] text-[clamp(1.8rem,3.4vw,2.6rem)] font-semibold leading-[1.08] tracking-[-0.03em]")}>Three parts of the shell, redone.</h2>
      </Reveal>
      <div className="mt-10 grid gap-4 lg:grid-cols-3">
        <Reveal className="flex">
          <FeatureCard
            title="Dynamic Island for desktop"
            text="Charging plays Glow Edge or Aurora around the island. Wi-Fi and Bluetooth connections, volume, brightness and focus show up there too. Hover it for music and a drop shelf."
            foot="Hover the island to open it."
          >
            <IslandDemo />
          </FeatureCard>
        </Reveal>
        <Reveal className="flex" delay={70}>
          <FeatureCard
            title="Chameleon quick settings"
            text="The panel takes its tint from your wallpaper. Wi-Fi and Bluetooth tiles toggle on the left and open a switcher on the chevron, without leaving the panel."
            foot="Open the chevron on Wi-Fi or Bluetooth."
          >
            <QuickSettingsDemo />
          </FeatureCard>
        </Reveal>
        <Reveal className="flex" delay={140}>
          <FeatureCard
            title="Taskbar previews and Settings"
            text="Hover an app to see every open window. Close one with × or a middle click and focus stays where it is. Settings has a low power mode that pauses live wallpapers."
            foot={<>Close a card with <span className="text-slate-300">×</span>, or <a href="#/workspace" className="text-slate-300 underline decoration-white/20 underline-offset-4 hover:text-slate-50">open the workspace</a>.</>}
          >
            <PreviewDemo />
          </FeatureCard>
        </Reveal>
      </div>
    </section>
  );
}

const CHANGES: [string, string][] = [
  ["Windows", "Updater orders release candidates by number, so rc10 is newer than rc9. Install rc10 or later by hand once."],
  ["Windows", "Optional desktop clock behind your windows. Wallpaper studio check on a Windows runner."],
  ["Workspace", "Dynamic Island: charging effects, Wi-Fi, Bluetooth, volume, brightness, focus, media and a drop shelf."],
  ["Workspace", "Five calm wallpapers replace the twelve noir and comic ones. Palettes are cached for instant switching."],
  ["Workspace", "Low power mode and hidden-tab pausing for live wallpapers."],
];

function Release() {
  return (
    <section id="changelog" className="mx-auto mt-28 max-w-[1100px] scroll-mt-20 px-5">
      <Reveal>
        <Card className="overflow-hidden">
          <div className="grid lg:grid-cols-[1.05fr_1fr]">
            <div className="border-b border-white/[0.07] p-6 sm:p-8 lg:border-b-0 lg:border-r">
              <div className="flex items-center gap-2.5">
                <h2 className={cx(H, "text-[24px] font-semibold tracking-[-0.03em]")}>Whirlpool <span className={MONO}>{VERSION}</span></h2>
                <span className="rounded-full border border-white/[0.09] px-2 py-0.5 text-[11px] leading-4 text-slate-400">Pre-release</span>
              </div>
              <ul className="mt-6 divide-y divide-white/[0.06] text-[13.5px] leading-6">
                {CHANGES.map(([k, t]) => (
                  <li key={t} className="grid grid-cols-[84px_1fr] gap-3 py-3 first:pt-0">
                    <span className="font-mono text-[11.5px] leading-6 text-slate-500">{k}</span>
                    <span className="text-slate-300 [text-wrap:pretty]">{t}</span>
                  </li>
                ))}
              </ul>
              <dl className="mt-6 grid grid-cols-[84px_1fr] gap-x-3 gap-y-1.5 text-[12.5px]">
                <dt className="font-mono text-[11.5px] text-slate-500">Requires</dt>
                <dd className="text-slate-400">Windows 10 or 11, x64 or ARM64. No admin rights.</dd>
                <dt className="font-mono text-[11.5px] text-slate-500">Idle</dt>
                <dd className="text-slate-400">About 24 MB of memory, 0% CPU while the dock sleeps.</dd>
              </dl>
            </div>
            <div className="p-6 sm:p-8">
              <a href={EXE_URL} className="flex h-11 items-center justify-center gap-2 rounded-full bg-white text-[14px] font-medium text-zinc-950 transition-colors hover:bg-zinc-200"><Ico n="download" size={16} /> Download .exe installer</a>
              <ul className="mt-5 space-y-1">
                {FILES.map((f) => {
                  const m = META[f.name];
                  return (
                    <li key={f.name}>
                      <a href={f.url} className="group -mx-2 flex items-center gap-3 rounded-lg px-2 py-2 transition-colors hover:bg-white/[0.04]">
                        <span className="min-w-0 flex-1">
                          <span className="block text-[13.5px] font-medium text-slate-200">{f.kind} · {f.arch}</span>
                          <span className={cx(MONO, "block truncate text-[11.5px] text-slate-500")}>{f.name}</span>
                          {m?.sha && <span className={cx(MONO, "block truncate text-[10.5px] text-slate-600")} title={m.sha}>sha256 {m.sha.slice(0, 24)}…</span>}
                        </span>
                        {m?.size && <span className={cx(MONO, "text-[12px] text-slate-500")}>{m.size}</span>}
                        <Ico n="arrowR" size={15} className="text-slate-600 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-slate-300" />
                      </a>
                    </li>
                  );
                })}
              </ul>
              <div className="mt-5 flex flex-wrap gap-x-5 gap-y-1.5 border-t border-white/[0.07] pt-4 text-[12.5px] text-slate-400">
                <a href={RELEASE_URL} className="underline decoration-white/20 underline-offset-4 hover:text-slate-50">Release notes</a>
                <a href={SUMS_URL} className="underline decoration-white/20 underline-offset-4 hover:text-slate-50">SHA256SUMS.txt</a>
                <a href={CAPTURES_URL} className="underline decoration-white/20 underline-offset-4 hover:text-slate-50">Windows captures</a>
                <a href={REPO} className="underline decoration-white/20 underline-offset-4 hover:text-slate-50">GitHub</a>
              </div>
            </div>
          </div>
        </Card>
      </Reveal>
      <p className="mt-10 pb-12 text-center text-[12px] text-slate-600">MIT licensed. Wallpapers are original artwork made for this project.</p>
    </section>
  );
}

export function Showcase() {
  const [ready, setReady] = useState(false);
  useEffect(() => setReady(true), []);
  return (
    <div id="top" className={cx("relative min-h-full overflow-x-clip bg-[#090a0f]", ready && "ready")}>
      <Nav />
      <main>
        <Hero />
        <Features />
        <Release />
      </main>
    </div>
  );
}
