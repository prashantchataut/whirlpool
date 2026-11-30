# Continuity (web workspace and showcase)

Living hand-off. Read first, update last. Rules are in `RULES.md`.

## What this is

A Vite + React 19 + Tailwind 4 app (stack unchanged) with two routes, switched by hash:

- `#/` the showcase site (`src/site/`): nav, hero with a live playground, three feature cards, release card.
- `#/workspace` the full-screen **Whirlpool web workspace**, a browser simulation of the shell (`src/os/`).

The workspace is a design simulation. It is **not** the native Windows program (Rust, `apps/dock`, `apps/settings`). Nothing here changes the Rust code.

## Layout

| Path | Role |
| --- | --- |
| `src/os/store.tsx` | Reducer + actions. Also the Dynamic Island queue: `triggerIslandNotification(payload)` (an action, and a module-level function that targets the primary workspace). Wi-Fi, Bluetooth, sliders, focus and charging call it. Persists to localStorage (key `-v3`, primary workspace only). |
| `src/os/Island.tsx` | The island. JS spring (stiffness 380, damping 28) on width/height/radius; content cross-fades; Glow Edge ring (rotating conic, transform only) or Aurora shimmer on the rim; Wi-Fi, Bluetooth (battery ring), HUD (volume, brightness, focus); hover/click card with Music and Shelf (drag files or type notes, kept in localStorage outside embedded frames). |
| `src/os/palette.ts` | `useWallpaperPalette`: samples the picture (64x40), publishes `--wp-*` variables. Curated accent and glow per wallpaper are authoritative; the picture contributes the tint. Palettes are cached in localStorage (`whirlpool-palette-v2:<id>`). |
| `src/os/Live.tsx` | `WallpaperLayer`: poster plus canvas layers `petals`, `stars` (twinkle + comet), `meadow` (light band + seeds). The rAF loop is stopped (not just skipped) when `paused` (low power mode), the tab is hidden, the canvas is off-screen, or reduced motion is on. |
| `src/os/Effects.tsx` | Full-screen `EdgeEffect`: Glow Edge (default), Aurora, Pulse Halo, Prism Silk. |
| `src/os/QuickSettings.tsx` | Chameleon glass panel, split-pill Wi-Fi/Bluetooth tiles, inline switchers. |
| `src/os/Taskbar.tsx` | Dock, tray, hover preview flyout (`×` per card, middle-click close, never focuses a window). |
| `src/os/Settings.tsx` | Six pages: Personalization (wallpapers, chameleon, taskbar), Dynamic Island, Network & Wi-Fi, Bluetooth, Charging & Glow Edge, Performance & System (low power mode, palette cache, display, about). |
| `src/site/*` | `Showcase.tsx` page, `demos.tsx` card demos built from the real components, `release.ts` version, links, per-file SHA-256 and size. |
| `scripts/shoot.mjs` | Playwright run at 1440x900 against `vite preview`: screenshots plus 21 assertions (island states and sizes, inline switching, slider HUD, `×` and middle-click close, cache, low power). Output in `screenshots/` (JPEG). |

## Decisions

- **Wallpapers.** Five original pictures generated for this project (about 1280 px wide, not native 4K) plus one CSS gradient. Sakura Serenity (default, live petals), Shinkai Twilight (live stars and comet), Ghibli Summer Meadow (live light band and seeds), Kyoto Torii Mist, Frosted Zen. The earlier noir and comic set was removed. No pictures from 4kwallpapers.com (403 to automation, personal use only).
- **Charging effects.** Glow Edge default, Aurora second. Surge is gone. Pulse Halo and Prism Silk remain as quiet extras.
- **Island motion.** The only element allowed to animate layout properties (see RULES 4). Everything inside it uses transform and opacity.
- **Site.** Flat `#12141c` cards on `#090a0f`, one hairline, white pill for the primary action, Inter Variable and JetBrains Mono Variable bundled with `@fontsource-variable` (no font CDN). Text wordmark, no logo image (AGENTS.md Rule 7). The hero frame is labelled as a simulation.
- **Release links.** Explicit tag URLs, because `releases/latest` skips pre-releases and this version is a pre-release.

## Verified

`tsc --noEmit`, `npm run build` and `node scripts/shoot.mjs` pass. Island states checked at 3x zoom: Glow Edge rim light and bloom, Aurora shimmer, Wi-Fi, Bluetooth with ring, HUD, expanded card.

## Not done / next

- Native Rust parity (island notifications, wallpapers, quick settings sub-pages in `apps/dock`). No Rust was touched; the Windows build cannot be compiled here.
- Wi-Fi, Bluetooth, media and battery are simulated data. No real radios.
- Live shaders do not feed back into the palette (it is read from the still picture).
- Wallpapers are about 1280 px; supply 4K art under `src/assets/wp/` if you license it.
- A personal access token was pasted into the chat for this session. Revoke it.
