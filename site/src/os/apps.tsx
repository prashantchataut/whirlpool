import { createContext, useContext, useEffect, useRef, useState } from "react";
import { APP_META, EFFECTS, NETWORKS, WALLPAPERS, WP_BY_ID, type AppId, type EffectId } from "./data";
import { VERSION } from "../site/release";
import { Ico } from "./Icons";
import { SettingsApp } from "./Settings";
import { useOS, type Win } from "./store";

export const ScaleCtx = createContext(1);
export const useScale = () => useContext(ScaleCtx);

export function appTitle(w: Win): string {
  return w.app === "settings" ? "Whirlpool Settings" : w.data.title ?? APP_META[w.app].name;
}

export function AppGlyph({ app, size = 18 }: { app: AppId; size?: number }) {
  const hue = APP_META[app].hue;
  const n = { browser: "globe", terminal: "terminal", notes: "note", settings: "gear" }[app];
  return (
    <span
      className="flex shrink-0 items-center justify-center text-white"
      style={{ width: size * 1.6, height: size * 1.6, borderRadius: size * 0.5, background: `linear-gradient(160deg, hsl(${hue} 80% 62%), hsl(${hue + 24} 75% 40%))`, boxShadow: "inset 0 1px 0 rgba(255,255,255,.4), 0 2px 6px rgba(0,0,0,.35)" }}
    >
      <Ico n={n} size={size} sw={2} />
    </span>
  );
}

function BrowserApp({ w, preview }: { w: Win; preview?: boolean }) {
  const kind = w.data.kind as string;
  const hue = kind === "docs" ? 190 : kind === "board" ? 262 : 330;
  return (
    <div className="flex h-full flex-col bg-[#0d0f15] text-white">
      <div className="flex h-9 shrink-0 items-end gap-1 bg-black/30 px-2">
        <div className="flex h-7 max-w-[240px] items-center gap-2 rounded-t-lg bg-[#0d0f15] px-3 text-[12px]">
          <span className="h-3 w-3 rounded-full" style={{ background: `hsl(${hue} 80% 60%)` }} />
          <span className="truncate">{w.data.title}</span>
        </div>
      </div>
      <div className="flex h-9 shrink-0 items-center gap-2 border-b border-white/[0.06] px-3">
        <Ico n="chevL" size={14} className="text-white/40" />
        <Ico n="chevR" size={14} className="text-white/40" />
        <div className="flex h-6 flex-1 items-center gap-1.5 rounded-full bg-white/[0.07] px-3 text-[11.5px] text-white/60">
          <Ico n="lock" size={11} /> {w.data.url}
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-hidden p-5">
        {kind === "docs" && (
          <div>
            <div className="text-[11px] font-semibold uppercase tracking-widest" style={{ color: `hsl(${hue} 80% 65%)` }}>Release notes</div>
            <h3 className="mt-1 text-[22px] font-bold tracking-tight">Whirlpool 4.2</h3>
            <p className="mt-1 max-w-md text-[13px] text-white/55">A dock that moves like water. Quick settings that take their colour from your wallpaper.</p>
            <ul className="mt-4 space-y-2 text-[13px] text-white/75">
              {["Switch Wi-Fi networks and Bluetooth devices without leaving quick settings", "Close any window from its taskbar preview", "Glow Edge is the default charging effect", "Liquid-glass brightness and volume sliders"].map((t) => (
                <li key={t} className="flex gap-2"><span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: `hsl(${hue} 80% 65%)` }} />{t}</li>
              ))}
            </ul>
          </div>
        )}
        {kind === "board" && (
          <div className="grid grid-cols-3 gap-3">
            {["Backlog", "In progress", "Shipped"].map((c, ci) => (
              <div key={c} className="rounded-lg bg-white/[0.04] p-2">
                <div className="mb-2 text-[11px] font-semibold text-white/50">{c}</div>
                {Array.from({ length: 3 - (ci === 1 ? 1 : 0) }).map((_, i) => (
                  <div key={i} className="mb-1.5 rounded-md bg-white/[0.06] p-2 text-[11.5px] text-white/75">
                    {["Hot corner dwell", "Inline Wi-Fi picker", "Preview close button", "Glow Edge default", "Settings redesign", "Chameleon palette"][ci * 2 + i]}
                    <div className="mt-1.5 h-1 w-8 rounded-full" style={{ background: `hsl(${hue + i * 40} 70% 60%)` }} />
                  </div>
                ))}
              </div>
            ))}
          </div>
        )}
        {kind === "gallery" && (
          <div className="grid grid-cols-3 gap-2">
            {WALLPAPERS.filter((x) => x.img).slice(0, 6).map((x) => (
              <img key={x.id} src={x.img} alt="" className="aspect-[16/10] w-full rounded-lg object-cover" />
            ))}
          </div>
        )}
      </div>
      {!preview && null}
    </div>
  );
}

function TerminalApp({ w, preview }: { w: Win; preview?: boolean }) {
  const { s, a } = useOS();
  const [val, setVal] = useState("");
  const end = useRef<HTMLDivElement>(null);
  const lines: string[] = w.data.lines ?? [];
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }); }, [lines.length]);

  const run = (cmd: string) => {
    const [c, ...rest] = cmd.trim().split(/\s+/);
    const arg = rest.join(" ");
    let out: string[] = [];
    switch (c) {
      case "": break;
      case "help": out = ["help  wifi  bluetooth  wallpaper [id]  effect [name]  neofetch  clear  exit"]; break;
      case "wifi": out = [s.wifi.on ? (s.wifi.connected ? `connected  ${s.wifi.connected}  ${NETWORKS.find((n) => n.ssid === s.wifi.connected)?.band ?? ""}` : "on, not connected") : "wifi off"]; break;
      case "bluetooth": out = s.bt.on ? s.bt.devices.filter((d) => s.bt.connected.includes(d.id)).map((d) => `connected  ${d.name}  ${d.battery}%`).concat(s.bt.connected.length ? [] : ["no devices connected"]) : ["bluetooth off"]; break;
      case "wallpaper":
        if (!arg) out = WALLPAPERS.map((x) => `${x.id.padEnd(16)}${x.name}`);
        else if (WP_BY_ID[arg]) { a.setWallpaper(arg); out = [`wallpaper -> ${WP_BY_ID[arg].name}`]; } else out = [`unknown wallpaper: ${arg}`];
        break;
      case "effect": {
        const e = EFFECTS.find((x) => x.id === arg || x.name.toLowerCase() === arg.toLowerCase());
        if (!arg) out = EFFECTS.map((x) => `${x.id.padEnd(8)}${x.name}`);
        else if (e) { a.setEffect(e.id as EffectId); out = [`charging effect -> ${e.name}`]; } else out = [`unknown effect: ${arg}`];
        break;
      }
      case "neofetch": out = [`whirlpool ${VERSION}`, "shell   dock + menu bar", "glass   chameleon", `effect  ${EFFECTS.find((x) => x.id === s.effect)!.name}`]; break;
      case "clear": a.setData(w.id, { lines: [] }); return;
      case "exit": a.close(w.id); return;
      default: out = [`${c}: command not found`];
    }
    a.setData(w.id, { lines: [...lines, `$ ${cmd}`, ...out].slice(-80) });
  };

  return (
    <div className="flex h-full flex-col bg-[#0a0c10] p-3 font-mono text-[12px] leading-[18px] text-emerald-200/90" onClick={() => !preview && document.getElementById(`t-${w.id}`)?.focus()}>
      <div className="thin-scroll min-h-0 flex-1 overflow-hidden whitespace-pre-wrap break-all">
        {(preview ? lines.slice(-14) : lines).map((l, i) => (
          <div key={i} className={l.startsWith("$") ? "text-white" : "text-emerald-200/80"}>{l}</div>
        ))}
        <div className="flex gap-2 text-white">
          <span className="text-emerald-400">$</span>
          {preview ? <span className="inline-block h-4 w-2 translate-y-[2px] bg-white/80" /> : (
            <input
              id={`t-${w.id}`}
              value={val}
              onChange={(e) => setVal(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Enter") { run(val); setVal(""); } }}
              aria-label="Terminal input"
              spellCheck={false}
              autoComplete="off"
              className="min-w-0 flex-1 bg-transparent text-white outline-none"
            />
          )}
        </div>
        <div ref={end} />
      </div>
    </div>
  );
}

function NotesApp({ w, preview }: { w: Win; preview?: boolean }) {
  const { a } = useOS();
  return (
    <div className="h-full bg-[#14130f] p-4 text-[#f3ecd8]">
      {preview ? <pre className="whitespace-pre-wrap font-sans text-[13px] leading-6">{w.data.text}</pre> : (
        <textarea value={w.data.text} onChange={(e) => a.setData(w.id, { text: e.target.value, title: e.target.value.split("\n")[0].slice(0, 28) || "Untitled" })} aria-label="Note" className="h-full w-full resize-none bg-transparent text-[13px] leading-6 outline-none" />
      )}
    </div>
  );
}

export function AppView({ w, preview }: { w: Win; preview?: boolean }) {
  switch (w.app) {
    case "browser": return <BrowserApp w={w} preview={preview} />;
    case "terminal": return <TerminalApp w={w} preview={preview} />;
    case "notes": return <NotesApp w={w} preview={preview} />;
    case "settings": return <SettingsApp />;
  }
}
