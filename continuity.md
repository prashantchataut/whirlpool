# Continuity

Living hand-off for Whirlpool. Read first, update last. (Rule 2 of [`AGENTS.md`](AGENTS.md).)

## What Whirlpool is

A standalone dock and menu bar for Windows 10/11. Two native Rust executables, no web view, no runtime:

- `whirlpool.exe`: the dock and menu bar (Win32 + DirectComposition + Direct2D), `apps/dock`. It also contains Settings: `whirlpool.exe --settings` runs the egui window from `apps/settings` (a library crate) in its own short-lived process.
- `installer/whirlpool.iss`: the Inno Setup script CI compiles into `Whirlpool-Setup.exe`
- `crates/whirlpool-core`: pure logic (layout, springs, genie, **procedural wallpapers**), tested anywhere
- `crates/whirlpool-shell`: Windows integration (taskbar takeover, wallpaper apply, clock, power...)
- `crates/whirlpool-config`: settings schema and persistence (`%APPDATA%\Whirlpool\config.json`)
- `site/`: the website (Vite + React + Tailwind), deployed to GitHub Pages

## Session 16: forensic audit, website showcase vs native app (branch `audit/v4.3-forensic`, docs only)

Requested: port the website's UI into the real app, replace "CSS-gradient" wallpapers with real 4K, ship `v4.3`. This session
did the audit (every row below was checked against the source at `fd5b55c`). **No Rust changed, no version bumped, no
release published**, because this environment has no Rust toolchain, no Windows and no way to run `whirlpool.exe`
(Rules 3 and 4 of `AGENTS.md`). The list under "Work for v4.3" is the ranked plan for a session that can compile and capture.
This file is the repository's `continuity.md` (the `CONTINUITY.md` of the brief; a second file differing only by case would
collide on Windows and macOS checkouts). The website's own log is `site/CONTINUITY.md`.

### What the last merged PR changed

PR #18 `Site: web workspace simulation and showcase redesign` (and the direct commits after it up to `fd5b55c`) touched
`site/**`, `site/screenshots/**`, `CHANGELOG.md`, docs. It touched **no** file under `apps/` or `crates/`. The Rust program
is therefore the rc10 program plus the rc11 version string.

### Why the released `.exe` shows the old UI (not a stale cache)

| Fact | Evidence |
| --- | --- |
| `.exe` is built from Rust only | `release.yml`: `cargo build --release --target ... -p whirlpool`; `installer/whirlpool.iss` wraps that one binary. Nothing under `site/` is an input. |
| The website is a separate pipeline | `pages.yml` builds `site/` (Vite + React) to GitHub Pages. It does not touch the release. |
| Version comes from the tag | `release.yml` rewrites `Cargo.toml` `version` at build time; `Cargo.toml` stays `4.2.0` on `main`. A bump needs a tag, not a manifest edit alone. |
| rc11 contained no UI change | Session 15 note above: the island, wallpapers and quick-settings work lived in `site/src/os/`. |
| No cached build is involved | CI uses a clean `windows-latest` checkout (`Swatinem/rust-cache` caches dependencies). |

### Website showcase vs the real app

| Area | Website (`site/src/os/`, a browser simulation) | Native app (Rust) at `fd5b55c` | Gap |
| --- | --- | --- | --- |
| Wallpapers | 5 wallpapers: pictures + gradients, 3 canvas live layers (`Live.tsx`) | **14 real Pexels photographs, 2560x1440 JPEG, embedded in the exe** (`assets/wallpapers/`, `ASSETS_LICENSES.md`) plus procedural wallpapers (`crates/whirlpool-core/src/wallpaper.rs`) | The gradient-wallpaper problem is in the *website* simulation, not the native vault. Native has no Sakura / Shinkai / Ghibli / Kyoto / Fuji themes, no live (animated) wallpaper layer, nothing at 3840x2160. |
| Wallpaper thumbnails | `<img>` cards | Settings Photos view renders the images (`apps/settings/src/photos.rs`) | No "4K UHD" / "LIVE" pills or resolution tags; the largest asset is 2560x1440. |
| Palette tinting | Palette cache; tints quick settings, island, settings | `quick.rs` `with_wallpaper(profile, dark, palette)` tints quick settings; the Settings window is not wallpaper-tinted | Island accents, taskbar flyout and Settings do not follow the wallpaper. |
| Charging animation | Glow Edge (default) and Aurora | `ChargingStyle` has **Halo, Edge, Tide, Bloom, Aurora, Surge**; **Surge is the default** (`crates/whirlpool-config/src/lib.rs:542,1011`, `apps/dock/src/charge.rs`, `apps/settings/i18n/en.json`) | Surge still ships and is the default; "Glow Edge" is called `Edge` and is not the default. Removing a variant needs a config migration (unknown values already read as the default, test at `lib.rs:1216`). |
| Wi-Fi / Bluetooth island notice | Island springs open with SSID / device + battery ring | `apps/dock/src/hud.rs` + `bluetooth.rs`: a DirectComposition **pill** on Wi-Fi / Bluetooth flips (session 9) | The pill shows the event, not SSID, device name or a battery ring; it is not the island. |
| Volume / brightness HUD | Island morphs into a level bar | Volume HUD works; brightness HUD is drawn but has **no event source** (sessions 9 and 10) | Brightness never triggers. |
| Expanded island | Media with waveform + drop shelf | Island with media and usage (`menubar/`, `player_draw.rs`); `drop.rs` exists | No live waveform (spectrum needs a loopback tap, session 13 "Not done"). |
| Quick settings Wi-Fi / Bluetooth | Pill: left toggles, chevron opens an inline picker | `quick.rs` `TileKind::Wifi / Bluetooth`: tiles **toggle the radio** through the Windows radio API | No chevron, no inline network list, no inline device switcher. |
| Quick settings glass | `backdrop-filter: blur(44px) saturate(190%)` | Real frosted backdrop (`whirlpool_core::glass::frost`, `GlassPanel`, session 7) | Native blurs the real screen already; strength and saturation are not tuned to the website values. |
| Settings window | Mica-style sidebar, live preview card on top, 52 px rows | egui window (`apps/settings/src/app.rs`, `ui.rs`, `design.rs`); sidebar labels vanish at 1024 px (open since session 9); no live desktop preview card | Different information architecture and sections; no "System & About" version badge in the website's layout. |
| Taskbar previews | Multi-instance cards with a top-right `x` | `thumbnails.rs` + `multi_window_view.rs`: DWM thumbnails per window | No close button and no middle-click close. |
| Version | n/a | `Cargo.toml` `4.2.0`, tag `v4.2.0-rc11` (pre-release) | `releases/latest` still resolves to the stable `v4.1.0` because every 4.2 build is a pre-release. |

### Wallpaper sourcing (what is and is not possible)

- 4kwallpapers.com answers CI runners and this sandbox with HTTP 403 and licenses pictures for personal desktop use only (session 13). Not usable for redistribution in an `.exe`.
- Makoto Shinkai and Studio Ghibli frames are copyrighted film art; they cannot be bundled in an MIT-licensed release. "Inspired by" artwork has to be original (painted or generated, and licensed to the project).
- Pexels and Unsplash photographs are redistributable. Eight 3840x2160 files re-encoded as JPEG or WebP would grow the exe by roughly 20 to 30 MB. **Decide: embed, or opt-in download with a checksum.** The repo avoids network traffic by default (`AGENTS.md` rule 5 and the privacy notes).
- A live wallpaper in the native app needs a new renderer: the wallpaper is applied with the Windows desktop API (`whirlpool-shell`), which has no animation. Option: a `WorkerW`-parented DirectComposition window drawing petals or stars, stopped on battery saver and full-screen.

### Work for v4.3 (ranked; each is Rust, compiled and captured on `windows-latest`)

1. Charging: remove `Surge`, make `Edge` ("Glow Edge") the default, migrate stored `Surge` to `Edge`, delete the strings and the `charge.rs` branch; tests in `whirlpool-config`.
2. Taskbar previews: close button + middle-click in `multi_window_view.rs` (post `WM_CLOSE` to that `HWND`, relayout the remaining cards); capture scenario in `scripts/drive.ps1`.
3. Quick settings: chevron on the Wi-Fi and Bluetooth tiles; inline list from WinRT `WiFiAdapter` / `Radio` + `DeviceInformation`; connect / disconnect; fire the island notice.
4. Island notices for Wi-Fi and Bluetooth with SSID, device name and battery ring (extend `hud.rs`); brightness event source.
5. Wallpapers: new 3840x2160 licensed assets, "4K UHD" / "LIVE" pills and resolution tags in `photos.rs`, theme entries; live layer behind a setting.
6. Settings: tinted sidebar, live preview card, 52 px rows, About badge with the version.
7. Only then: bump to `4.3.0`, tag `v4.3`, let `release.yml` build; capture the five scenes with `scripts/drive.ps1` on a runner (the only valid screenshots of the real app).

### Not done this session, stated plainly

Everything in "Work for v4.3". No screenshots of the real app exist for this session: `site/screenshots/` is the browser simulation and `docs/captures/` holds the real runner captures of earlier builds. No release, no tag, no `.exe`. Git identity: `prashantchataut` / `prashantchataut@users.noreply.github.com`, no trailers. A personal access token was pasted into the chat again: revoke it at https://github.com/settings/tokens.

## Session 15 (main, pre-release 4.2.0-rc11)

The directive for this session described a desktop app with CSS springs. The Windows program is native Rust and cannot be compiled in the sandbox (no Windows target, Rule 3), so the Dynamic Island, wallpapers, quick settings and Settings work was done in the web workspace in `site/` and nothing native was touched. The `.exe` in the release is the CI build of the Rust code at the tag; this session changed no Rust. Details are in `site/CONTINUITY.md`.

| Area | Change | Where |
| --- | --- | --- |
| Island | `Island.tsx`: spring (stiffness 380, damping 28), queue + `triggerIslandNotification`, charging (Glow Edge / Aurora), Wi-Fi, Bluetooth, HUD, media + shelf | `site/src/os/{Island,store}.tsx` |
| Wallpapers | Five original pictures/gradients, three canvas live layers (petals, stars + comet, meadow) | `site/src/os/{data.ts,Live.tsx}`, `site/src/assets/wp/` |
| Performance | Low power mode, rAF stopped when hidden/off-screen, palette cache in localStorage | `site/src/os/{palette.ts,Live.tsx,Settings.tsx}` |
| Site | Four sections, no gradients, Inter + JetBrains Mono, live playground | `site/src/site/` |

Version note: the directive named `v2.5.0`, which would sort below every `4.x` tag and break the updater's ordering, so the release is the next real tag, `v4.2.0-rc11` (already in CHANGELOG), published as a pre-release by the tag workflow. Links on the site name the tag because `releases/latest` skips pre-releases. Release run 46379776939 built `v4.2.0-rc11` (installer hash checked against SHA256SUMS.txt). A personal access token was pasted into the chat again: revoke it.

## Session 13 (main, pre-release 4.2.0-rc10)

Capture staging is now `scripts/showcase.ps1` + `scripts/stage-media.ps1` (WinRT media session, run with Windows PowerShell 5.1, cover drawn at run time). 4kwallpapers.com pictures cannot be used in public captures (403 from hosted runners and a personal-use-only policy); do not add them to the repository. Next, ranked: desktop clock widget layer, island progress bar, spectrum bars (loopback tap), file shelf capture with real files, signed installers. A personal access token was pasted into the chat again this session: revoke it.

## Session 11 (main, pre-release 4.2.0-rc8)

| Area | Change | Where |
| --- | --- | --- |
| Search | `units.rs` (conversion), palette `Kind::{Window,Setting,Widget}`, `Mode::{Windows,Settings,Widgets}`, `answer()`; UI rows and chip | `crates/whirlpool-core/src/{units,palette}.rs`, `apps/settings/src/palette.rs`, `i18n/en.json` |
| Config | `battery_alerts`, `battery_alert_levels`, `meetings_ics`, `widget_profile`, `workspaces`, `audio_presets`, `panel_idle_close_secs`, `Config::safe_mode()` | `crates/whirlpool-config/src/{lib,extras}.rs` |
| Dock | `BATTERY_TIMER` (62, 60 s, only with a battery), `--safe-mode` (env `WHIRLPOOL_SAFE_MODE`, applied at the two config load points), `--widgets` | `apps/dock/src/{app,main}.rs` |
| Toast | `remind::message_toast_script` (plain text only), `update::notify` | `crates/whirlpool-update`, `apps/settings/src/update.rs` |
| Unwired logic | `tilewin`, `ics`, `lifetime`, `battery` (battery is wired) | `crates/whirlpool-core/src/` |
| Study | `scripts/study3.ps1`, `study3.yml`, secret `STUDY3_SOURCE`, `STUDY-3.md` | |

Next, ranked: wire `lifetime` into the Start grid, overview and palette (measured 340 MB after dismissal); capture and review the palette; widget UI over the profile; workspaces over `tilewin`. Tooling note: this sandbox now has a Rust toolchain, so core, config and update crates are tested locally; Windows code is still compiled only in CI. A personal access token was pasted into the chat for this session: it should be revoked.

## Session 10 (main, pre-release 4.2.0-rc7)

Merged the PR #17 code to main, fixed the site's download links (they used `releases/latest`, which is v4.1.0), published `v4.2.0-rc7` and ran the updater rc6 to rc7 on a runner (green). No Rust was changed beyond the merge. Next: the items under "Not done" in `STATUS.md`, starting with the Settings sidebar at 1024 px and the wallpaper crossfade. Use explicit tag URLs on the site until a stable release exists.

## Session 9 (main, pre-release 4.2.0-rc6)

| Area | Change | Where |
| --- | --- | --- |
| HUDs | In-process DirectComposition pill for volume (from the menu bar's `AudioWatch` via `menu_bar_audio_changed`), Wi-Fi (second `NetworkWatch`, only offline/Wi-Fi flips), Bluetooth (`Radio.StateChanged`, one short thread at start). CPU-drawn bitmaps, compositor animation (inset clip for the fill). Timer 61 while up. Config `hudEnabled`. Brightness: drawn, no trigger. | `apps/dock/src/{hud,bluetooth,app}.rs`, `menubar/mod.rs::hud_volume` |
| CLI | `whirlpool --hud volume\|muted\|brightness\|wifi\|bluetooth N` posts `HUD_COMMAND` to the running dock (used by the capture driver). | `main.rs`, `app.rs::request_hud` |
| Settings | `ui::slider` replaces every `egui::Slider`. | `apps/settings/src/ui.rs` |
| Driver | Scenario `hud: ...` (matrix id `hud`), in the DPI pass as `hud`. | `scripts/drive.ps1`, `docs/capture-matrix.json` |
| Site | `Captures.tsx` with real runner screenshots; roadmap and headlines. | `site/` |

Gotcha: timer ids share one namespace per window; `app.rs` already used 41 (wallpaper). Next: brightness event source, Settings sidebar at narrow widths, wallpaper crossfade, app copy audit.

## Sessions 5 and 6 (PR #11 merged; PR #12 open; intended pre-release 4.2.0-rc4, not tagged yet)

| Area | Change | Where |
| --- | --- | --- |
| Core | `tiles` (grid pack, reorder, drop target), `notify` (bounded history, fold repeats, file format), `corners` (dwell state machine), `iconstyle` (four styles), `glass` (refraction shader on the CPU). All unit-tested (172 tests). | `crates/whirlpool-core/src/` |
| Config | `quickTiles`, `hotCorner*`, `dockIconStyle`, `dockIconTint`, `glassRefraction`, `glassStrength`, `notificationHistory`. Unknown values read as defaults. | `crates/whirlpool-config/src/lib.rs` |
| Windows | `chrome.rs`: `round_window` clips to a rounded region (no dependence on window alpha: the DirectX fallback draws black corners otherwise), `capture` grabs the screen behind a panel, `GlassPanel` refracts it. | `apps/settings/src/chrome.rs` |
| Panels | `--notifications` (history), `--notify "title" "body"` (script entry), quick panel reads `quickTiles`. | `notify_center.rs`, `quick.rs`, `apps/dock/src/main.rs` |
| Settings | Cards with live previews: tiles (Menu bar), hot corners (Windows), icon style (Dock), glass (Personalize). | `apps/settings/src/extras.rs` |
| Dock | Hot corner timer (only while a corner is set, never over full-screen), icon restyle at the single load point. | `apps/dock/src/app.rs`, `assets.rs` |
| Study | `scripts/study.ps1`, `observe-install.ps1`, `study.yml` (reference supplied by repository secrets; never named in the repo). `drive.ps1` waits for windows by title and dismisses stray Windows flyouts. | `scripts/`, `.github/workflows/` |

### Wiring state of presets, Launchpad and drag (checked against runner captures, run 45403289477, session 6)

| Area | State | Where |
| --- | --- | --- |
| Island presets | Closed and open island follow the preset (collapsed width with 2+ providers fixed in `trigger_layout_for`). All four captured and different. | `apps/dock/src/menubar/{layout,mod}.rs`, `docs/captures/session6/02-island-*` |
| Launchpad (Start grid) | Own process (`whirlpool --launchpad`, toggles). The dock Start tile (real click captured) and `launchpadHotkey` open it; search, arrow keys and the app list are captured. The placeholder is painted by us (egui's hint colour was invisible). | `apps/settings/src/launchpad.rs`, `apps/dock/src/{app,main}.rs` |
| Drag motion | `drag.rs`: thread only during a move, shadow window directly behind the dragged window, snap preview, spring settle. Shadow aligned, subtle (strength raised in session 6). The grey box in drag captures is Windows' own snap preview (it also shows with motion off). `core::dragmotion` unused. | `apps/dock/src/drag.rs`, `docs/captures/session6/07-drag-*` |

Runner driver: `scripts/drive.ps1` captures with BitBlt+CAPTUREBLT (layered windows included), clicks the real Start tile and sends real arrow keys. The Screenshots workflow runs on push only for older branches; for a new branch start it with `workflow_dispatch`.

Not started: HUDs (wifi, Bluetooth, volume, brightness), DPI pass at 100/150/200 percent, Settings redesign. Copy audit: partial (see STATUS.md). `4.2.0-rc4` is described above but not tagged yet.

### Next (ranked)

0. HUDs, DPI pass, Settings redesign (see STATUS.md). 1. Panel memory and start time without OpenGL (about 300 MB, 7 s). 2. Own window overview with DWM thumbnails. 3. Palette action icons and placeholder contrast; snap preview look. 4. Feed the update reminder and charging events into the history. 5. Rename "Launchpad". 6. Real-desktop run of everything above; signing.

Runner caveat: the screenshot runner shows its own system dialogs (paging file, performance options) behind panels; they appear refracted in the glass and are not Whirlpool.

## Session 7 (branch `feat/gaps-session-6`, PR #12, pre-release 4.2.0-rc5)

| Area | Change | Where |
| --- | --- | --- |
| Window overview | `whirlpool --overview` (toggles; `--overview-compat` for DirectX). Cards from `WindowTracker::list`; DWM thumbnails registered against the panel's own window (found by title); re-listed every 2 s while open. Packing and arrow steps are pure and tested in core. Hot-corner action `WindowOverview` and a palette action open it. | `apps/settings/src/overview.rs`, `crates/whirlpool-core/src/overview.rs`, `apps/dock/src/main.rs` (`open_overview`), `apps/dock/src/app.rs` |
| Glyphs | Shape-drawn icons, reusable as the fallback for windows and apps without an icon. | `apps/settings/src/glyphs.rs` |
| Palette | Painted placeholder and magnifier, glyph tiles, "Show all windows" action, selection as tint plus border. | `apps/settings/src/palette.rs` |
| Driver | Overview scenario (three Notepads and a PowerShell; open, Right, hover, Enter; logs whether it closed and the foreground changed). | `scripts/drive.ps1` |

Tooling note: the sandbox that wrote this ran `cargo test -p whirlpool-core` but cannot type-check the `windows` crate (out of memory), so CI compiled the Windows code. The docs of session 6 say rc4 is untagged; a `v4.2.0-rc4` pre-release exists.

### Next (ranked)

1. App icons in overview captions (reuse the Start grid icon loader); overview hotkey and a Settings card with a live preview. 2. Palette: drop the repeated "Action" label. 3. Panel memory and start time without OpenGL (about 300 MB, 7 s; unchanged). 4. Exit takes about 1.1 s (reference 0.3 s). 5. Re-capture and review the Start grid and drag ghost. 6. Real-desktop run; signing.

## Version 4.2.0-rc3: what changed

| Area | Change | Where |
| --- | --- | --- |
| Updates | Reminder toast through hidden Windows PowerShell with its own notification identity (`HKCU\\Software\\Classes\\AppUserModelId\\Whirlpool`). Cadence lives in `State::reminder_due` / `note_reminded` (`reminded`, `reminded_at`, `reminder_count` in `updates\\state.json`). Config `updateReminders` (default on); `updateOnStartup` default now on. | `crates/whirlpool-update/src/{remind,state}.rs`, `apps/settings/src/update.rs`, `apps/dock/src/app.rs` |
| Core | `island`, `launchpad`, `dragmotion`: pure and tested. (Island and Launchpad were wired later; see Session 5.) | `crates/whirlpool-core/src/` |
| Site | No logo images; Roadmap replaces "Not done yet"; version 4.2.0-rc3. | `site/` |

### Next (ranked)

1. Wire `island::Preset` into `menubar.rs` (`ISLAND_SINGLE_WIDTH`, `ISLAND_EXPANDED_WIDTH`, `ISLAND_ROW_HEIGHT`, `trigger_layout`) and add a Settings row; update the layout tests. 2. Launchpad window (separate process like the overlay; use `launchpad::{fit, hit, search}`). 3. Decide the drag-motion shell design. 4. Run the reminder on a real desktop. 5. Signing (SIGNING.md).

## Version 4.1.0: what changed

| Area | Change | Where |
| --- | --- | --- |
| Menu bar | `menuBarPosition: top \| bottom` (`BarPosition`). On the bottom the bar and its popup are two sibling containers (`bar_layer`, `popup_layer`) placed in one window; `layout_y` maps window-local pointer y back to the layout the bar is drawn in (bar at 0, popup below), so `island_hits`, zones and the usage viewport are untouched. `window_top`, `anchor_y`, `in_panel_rows` replace the old top-only arithmetic. | `apps/dock/src/menubar.rs` |
| Menu bar | `NCHITTEST` and the click-away hook use `BAR_AT_BOTTOM`, `PANEL_TOP`; reveal/hide slides toward the bar's own edge (`reveal_lift` is signed); AppBar reserves `Edge::Bottom`; the edge watcher reveals from the bottom (`set_menu_bar_bottom`). | `menubar.rs`, `edge_watch.rs` |
| Menu bar | Bottom edge forces the island to the Bubble style (a notch is welded to the top edge). | `draw_island` |
| Settings | "Screen edge" row; "Bar position" (alignment) is now "Alignment". | `apps/settings`, `i18n/*.json` |
| Notices | `NOTICE` is short; upstream MIT notice (required) moved to `THIRD_PARTY_LICENSES.md`, installed and zipped. | root, installer |
| Site | Four more Pexels photographs, Screen edge control and bottom-bar preview in the lab, caption fix. | `site/` |
| Skills | Added `theme-factory`, `webapp-testing`, `animation-vocabulary`, `review-animations`. | `.agents/skills/` |

### 4.1 verification notes

- Verified: `cargo fmt`, `cargo test --workspace` and `cargo build --release -p whirlpool` pass on `windows-latest` CI; the config test for `menuBarPosition` passes. The site was built and rendered in headless Chromium (renders in `docs/renders/`).
- **Not verified on a real desktop:** every bottom-bar behaviour (hit testing, popup placement, reveal strip, AppBar stacking with a bottom dock, flyout anchors). Treat as untested until someone runs it.
- Known gap: with the dock also on the bottom edge both reserve the edge; Windows stacks AppBars, but the dock's own placement was not adjusted for a floating bar.
- Settings not opening: 4.0 added the DirectX retry, but 4.0 was never tagged, so installed users still had 3.0. 4.1 is the first release containing it. Cause on affected machines is unconfirmed; `%LOCALAPPDATA%\Whirlpool\whirlpool.log` now records the failure.

### Next (ranked)

1. FPS and system-info overlay (one popup, 1 s timer only while visible; DWM `cFramesDisplayed` delta for fps). 2. Dynamic island presets (size, position, expansion). 3. Spring animation for dragged and floating windows. 4. Code signing (SignPath Foundation). 5. Wallpaper rotation.

## Version 4.0.0: what changed

| Area | Change | Where |
| --- | --- | --- |
| Charging | `halo` redrawn as a minimal pill; new `bloom` (bottom glow) and `aurora` (top ribbons). Both are CPU-drawn soft bitmaps animated by compositor keyframes, like the other styles. | `apps/dock/src/charge.rs` |
| Motion | `AnimationStyle::{Dreamy, Rapid}`, `StartupAnimation::Float`. | `crates/whirlpool-config` |
| Menu bar | `BarTint::{Violet, Mint, Sunset, Slate, Sand}`. | `crates/whirlpool-config`, Settings |
| Settings | eframe has both `glow` and `wgpu` (DX12 only). `whirlpool.exe --settings` tries OpenGL; on error or panic it starts `--settings-compat` (DirectX). | `apps/dock/src/main.rs`, `apps/settings/src/lib.rs` |
| Site | New site: live desktop/dock/menu bar renders, a working Settings lab, six charging previews, trust section. Source in `site/`. | `site/` |
| Docs | README rewritten with renders (`docs/renders/`, generated from the site, **not** captures of Windows). | README |

### 4.0 verification notes

- Verified here (Linux): `whirlpool-config` tests (29 pass). The dock and settings crates were **not** compiled on this machine (the `windows` crate needs more RAM than the sandbox has); CI on `windows-latest` is the compiler.
- **Not verified on a real desktop:** Bloom, Aurora, the new Halo, the DirectX fallback. They are written against the same helpers as Edge and Tide.
- The site's charging previews are CSS, not captures.

### Bottom-edge menu bar: the plan (not started in code)

The bar window is one `visual_height` tall: bar at `y = 0`, popup panel at `y = bar_height + PANEL_GAP` (`popup_surface`, `IslandGeometry::top`). For a bottom bar:
1. Put the bar visuals and the popup in two sibling containers; offset the bar by `visual_height - bar_height`, the popup above it.
2. Map pointer `y` in `hover`/`click` (`island_hits`, lines using `bounds.bottom`) through one `to_layout_y`.
3. Mirror `BAR_TOP/BAR_BOTTOM/PANEL_BOTTOM` for bottom, `Edge::Bottom` in `place()`, and the edge watcher's reveal strip.
4. Config key `menuBarPosition: top|bottom`; Settings row under *Menu bar*.
It touches ~15 sites and needs a real desktop to verify, hence it was not guessed at.

### Next (ranked)

1. Bottom-edge bar (above). 2. FPS / system-info overlay (one popup, 1 s timer only while visible). 3. Charging preview button (settings -> dock IPC). 4. Wallpaper rotation. 5. Launchpad-style start grid.

## Version 3.0.0: what changed

| Area | Change | Where |
| --- | --- | --- |
| Charging | Four styles: `surge`, `halo` (capsule), `edge` (liquid glass screen edges, colour by level), `tide`. Glows are drawn at 1/4 resolution and stretched by the compositor. | `apps/dock/src/charge.rs` |
| Menu bar | `menuBarTint`, `menuBarAlign`, `menuBarWidth`, `menuBarBorder`; width and alignment are applied in `inset_screen`. | `menubar.rs`, config |
| Wallpapers | Tidal, Halftone, Ripple, Silk styles; 66 presets. | `crates/whirlpool-core/src/wallpaper.rs` |
| Motion | Animation styles Fluid and Brisk, startup Drift and Dart, drop-down chooser. | config, `ui::choose` |
| Crab | Off by default, key renamed to `crab`. | config |
| Size | `reqwest` uses native TLS (no aws-lc); `opt-level = "s"`. | `apps/dock/Cargo.toml`, `Cargo.toml` |
| Settings | Error dialog if the window fails to open. | `apps/dock/src/main.rs` |
| License | Own notice in `LICENSE`; `NOTICE` kept and installed. | root |

### 3.0 verification notes

- Verified here (Linux): `whirlpool-core` and `whirlpool-config` tests and a contact sheet of the new wallpapers. Windows code is built and tested by CI only.
- **Not verified on a real desktop:** the four charging animations, the narrower floating bar, the drop-down widths in Settings.
- **Not done: menu bar on the bottom edge.** The bar, its panels and the island assume the top edge (`BAR_TOP`, `place()`, panel geometry). It needs its own pass before more bar options are added.
- Not started: dock themes and opacity, dynamic-island presets, per-monitor wallpapers, a wallpaper rotation timer, a charging preview button in Settings.
- Site: the charging section is a CSS preview of the motion, not a capture of Windows.

## Version 2.0.0: what changed

| Area | Change | Where |
| --- | --- | --- |
| One program | Settings is a library inside `whirlpool.exe`; `--settings` runs it, one window at a time (named mutex, raises the first). A second launch of the dock opens it. | `apps/settings/src/lib.rs`, `apps/dock/src/main.rs` |
| Installer | Per-user Setup (Inno Setup) built by the Release workflow; portable zip and `install.ps1` stay. | `installer/`, `.github/workflows/release.yml` |
| Logo | Settings uses `assets/brand/whirlpool-256.png` for its icon and header; the ICO has BMP frames for 16-128 px and PNG for 256. | `apps/settings/src/lib.rs`, `assets/brand/` |
| Charging | `charge.rs`: medallion, level ring, bolt, ripples, driven by compositor keyframes. `chargingStyle` = surge / halo. The crab is no longer used for the charger. | `apps/dock/src/charge.rs`, `app.rs::start_charge` |
| Menu bar | `menuBarStyle` (docked/floating), `menuBarSize`, `menuBarInset`, `menuBarGap`, `menuBarRadius`; height and gap are atomics read by the geometry code. | `menubar.rs` (`bar_height`, `inset_screen`, `float_px`) |
| Wallpapers | Aurora, Topo, Grid and Dither styles, 30 presets (54 total). | `crates/whirlpool-core/src/wallpaper.rs` |

## Version 1.0.0: what changed

| Area | Change | Where |
| --- | --- | --- |
| Brand | New logo: luminous three-arm vortex on a glass squircle. Generated, reproducible. | `scripts/make_icon.py`, `assets/brand/` |
| Brand | Standalone identity: no "fork of" wording in README, site, metadata. MIT notice kept in `LICENSE` as the license requires. | README, site, `Cargo.toml` |
| Screen fit | Settings window sizes itself to the monitor's work area and scale; declares per-monitor DPI v2 in its manifest (it had none). | `apps/settings/src/main.rs`, `build.rs` |
| Taskbar | Hiding the Windows taskbar now has a second layer (empty window region) and a 5 s repair check, so it stays hidden when Explorer resets it. Fully restored on exit / `--restore`. | `crates/whirlpool-shell/src/taskbar.rs`, `apps/dock/src/app.rs` |
| Wallpapers | 24 procedural wallpapers (vortex, mesh, horizon) rendered at the exact screen resolution, plus Shuffle. No downloads, no assets. | `crates/whirlpool-core/src/wallpaper.rs`, settings **Personalize** |
| Motion | `animationStyle` (Relaxed / Smooth / Snappy) scales every spring. | config, `app.rs::tick` |
| Startup | `startupAnimation` (Off / Glide / Rise / Swift): the dock rises from its edge. | `app.rs` |
| Quit | The dock sinks into its edge before exiting (`begin_smooth_quit`). | `app.rs` |
| Charging | `chargingAnimation` toggles the charging crab separately from other mascot moments. | `app.rs::power_moment` |
| Menu bar | Tint strength, show/hide date, 24h / 12h / Windows clock. | `menubar.rs`, `system::clock_text_with` |
| Trust | Version info + manifest in both exes, SHA-256 sums, build provenance attestation, `docs/TRUST.md`, optional Authenticode signing step. | `.github/workflows/release.yml` |
| Site | Rebuilt from scratch: glassmorphism + dithered "data" theme. | `site/` |
| Skills | Seven design skills vendored and made a rule. | `.agents/skills`, `AGENTS.md` |

## Verified vs not verified

- Verified in CI (Windows MSVC): format, `cargo test --workspace`, release build. See the latest run on `main`.
- Verified locally (Linux): `whirlpool-core` and `whirlpool-config` unit tests, including all wallpaper presets.
- **Not verified by a human on a real Windows desktop:** dock rise/sink animations, the taskbar region layer, wallpaper
  application, settings window sizing at unusual scales. Please run the release and report problems.
- README/site images are design renders from the app's own palette and layout, not captures.

## Known limits / honest notes

- Windows may still show SmartScreen for a new, unsigned app. Reputation builds with downloads; Authenticode signing removes it
  (see `docs/TRUST.md`). `scripts/install.ps1` downloads with PowerShell, which does not add the Mark-of-the-Web.
- The menu bar can float and change height, but it stays on the top edge (**bottom edge is not done**). A bottom or floating bar needs reworking `HEIGHT`-based geometry in `menubar.rs`
  (island notch, panels, work-area reservation); it is the first item below.
- Menu bar density (height) was prototyped in config and removed: resizing a live appbar needs a full re-reserve.

## Backlog: quality-of-life ideas (ranked)

1. Menu bar on the bottom edge: panels must open upward, and the island and reveal logic assume the top.
2. Dock close animation for a single app icon (poof / shrink with neighbours sliding).
3. Launchpad-style app grid as a replacement Start menu (`whirlpool:start` entry exists in the dock).
4. Task menu: custom right-click entries (e.g. "Always on top", "Move to monitor").
5. Wallpaper rotation on a coarse timer (every N minutes), per-monitor wallpapers, light/dark auto-switch.
6. Dock themes (tint, border, shadow strength) and per-app icon overrides.
7. Seconds in the menu bar clock via a 1 s timer only while the clock menu is open.
8. Windows-on-ARM build in the release matrix.

## Release checklist

1. `cargo fmt --all`, `cargo test --workspace`, `python scripts/make_icon.py` (if brand changed).
2. Bump `version` in `Cargo.toml`; update `CHANGELOG.md`.
3. Tag `vX.Y.Z`. The Release workflow builds on Windows, writes `SHA256SUMS.txt`, attests provenance, publishes.
4. Check the release page: exes, zip, `install.ps1`, sums. Update the site's download links if names change.

## 2.0 verification notes

- CI (Windows MSVC) builds and tests the workspace. The charging animation and floating bar are **not verified on a real desktop by a human**.
- Local (Linux): `whirlpool-core` and `whirlpool-config` tests, including all 54 wallpapers; the new styles were reviewed on a contact sheet.
- Windows Defender / SmartScreen: unsigned binaries from a new project are flagged by reputation, not by content. See `docs/TRUST.md`. Submit each release at https://www.microsoft.com/wdsi/filesubmission and, when funds allow, sign with SignPath or Azure Trusted Signing (the workflow signs automatically if a certificate secret exists).

## Session 7 hand-off

Read `STATUS.md` first. New: `apps/settings/src/design.rs` (tokens, easing, stagger, `Backdrop`), `glass::frost` in core,
`Direction` A/B/C switches for Start and quick settings (A is the default; B and C stay behind the env vars until someone
deletes them). The capture driver takes `-Only <text>` and the Screenshots workflow has an `only` input, so one
scenario can be re-run in minutes: `gh workflow run screenshots.yml -f only=redesign`. Next: re-capture the Start grid on
the fallback build, then HUDs, DPI, Settings, crossfade, site.

## Session 8 (PR #17, `feat/session-8-redesign`, partial)

| Area | State | Where |
| --- | --- | --- |
| Capture gate | Merged in #16; fails on a missing window or a blank panel; sabotage proven red. Matrix: screens x 100/150/175 x x64/ARM64 (200 % is a real-hardware item). | `scripts/drive.ps1`, `docs/capture-matrix.json`, `.github/workflows/dpi.yml` |
| Start grid | Round 1 only: plate, monogram tile, two-line labels. Known: legacy icon frames, dots over the dock blur. | `apps/settings/src/launchpad.rs` |
| Quick settings | Rounds 1 to 4: custom slider (`design::slider`), dark tile tint, subtitle contrast measured 5.9:1. | `apps/settings/src/quick.rs`, `design.rs` |
| Not started | HUDs, Settings redesign, wallpaper crossfade and per-display sources, new site captures, release. | see STATUS.md |

How to iterate: push, run `dpi.yml` with `workflow_dispatch` on the branch (about 12 to 35 minutes), download the `dpi-*` artifacts, look, measure, repeat. The sandbox used here had no Rust toolchain; CI compiled everything.

## Web workspace and site redesign (branch feat/web-workspace-redesign)

`site/` now holds a browser simulation of the shell (`site/src/os`) and a redesigned showcase (`site/src/site`): wallpaper-tinted quick settings with inline Wi-Fi and Bluetooth pages, taskbar window previews with a close button, Glow Edge (default) and Aurora effects, liquid-glass sliders, redesigned Settings. Details, decisions and next steps are in `site/CONTINUITY.md` and `site/RULES.md`. The simulation is not the Windows program; no Rust was changed, so the same changes are still to port natively (quick settings sub-pages, preview close, default charge style, removal of Surge). 4kwallpapers.com pictures are not used (403 from automation, personal use only); wallpapers are original generated art. Renders are in `docs/previews/web-workspace/`. A personal access token was pasted into the chat again: revoke it.

## Forensic audit: website showcase vs. the native app (2026-11-30, against `a4a855a`, v4.2.0-rc11)

Method: read PR #18 (merged `07:06Z`) and the last 10 commits; list every file PR #18 touched; diff what `site/` shows against what `apps/dock`, `apps/settings` and `crates/*` implement; read `.github/workflows/release.yml`. Nothing was built or run natively (no Rust toolchain, no Windows in the audit sandbox).

### Why the released `.exe` never changed

| Fact | Evidence |
| --- | --- |
| PR #18 ("Site: web workspace simulation and showcase redesign") changed 65 files: `site/**` (36 under `site/src`), `docs/previews/**` (25 images), docs. **Zero `.rs` files.** | `gh pr view 18` file list; commit `38d8457` says "Browser workspace and showcase only; no Rust changed." |
| `release.yml` builds only `cargo build --release -p whirlpool` (`apps/dock`, which embeds `apps/settings`). `site/` is a separate Vite project deployed by `pages.yml` / `showcase.yml`. | `.github/workflows/release.yml`, root `Cargo.toml` members |
| So `v4.2.0-rc11` (tagged after PR #18) is a correct build of an **unchanged** Rust tree. The packager is not stale; there was nothing new to package. | `release.ts` points at the rc11 assets (`Whirlpool-Setup.exe`, `whirlpool-x64.exe`, ARM64, zips, `SHA256SUMS.txt`). |
| The "workspace" on the site is a React simulation of a *taskbar-style* shell. The native product is a *dock + menu bar* (Direct2D/DirectComposition in `apps/dock`) with an egui Settings and quick-settings window (`apps/settings`). They share a name and a palette, not an architecture. | `site/CONTINUITY.md` "design simulation"; `apps/dock/src/app.rs` (7,056 lines), `apps/settings/src/app.rs` (2,654 lines). |

### Discrepancy table

| Area | Website showcase (`site/src/os`) | Native app (Rust) | Gap |
| --- | --- | --- | --- |
| Default charge effect | Glow Edge default, Aurora second, **Surge removed** | `ChargingStyle` = Edge, Tide, Bloom, Aurora, **Surge (default, `#[serde(other)]`)**; Settings still lists "Surge" | No Glow Edge renderer. Surge is the default and the fallback for unknown values. |
| Island notifications | Wi-Fi connected/switched (SSID), Bluetooth connect/disconnect (name, battery ring), volume/brightness HUD, expanded Music + Shelf | `IslandPreset` is only a **size** (Compact/Wide/Expressive/Classic). `hud.rs` has `Kind::{Volume, Brightness, Wifi{bars}, Bluetooth{on}}` as a separate HUD window. `bluetooth.rs` only watches on/off. No SSID, no device name or battery, no connect/switch event source. | Event sources (WLAN notifications, BT device enumeration and battery) and island layouts are missing. HUD exists but is not an island morph. |
| Quick settings | Wallpaper-tinted glass, split-pill Wi-Fi/Bluetooth tiles with chevron opening inline network/device lists | `apps/settings/src/quick.rs` (egui): Wi-Fi/Bluetooth tiles **toggle the radio only** (`RadioKind` via Windows Radios API); wallpaper tint exists (`Look::with_wallpaper`). | No chevron, no network picker, no device switcher (needs WLAN/GATT/paired-device APIs and a new panel state). |
| Taskbar window previews | Cards per instance, top-right `×`, middle-click close, no focus change | `multi_window_view.rs` (DWM thumbnails; hover picker). It handles `WM_LBUTTONUP`/`WM_RBUTTONUP` and wheel. **No close control, no middle-click.** | Needs a hit-tested `×`, `WM_MBUTTONUP`, `WM_CLOSE`/`SendMessageTimeout` to the target HWND, card reflow. |
| Settings window | Six pages, sidebar, live preview card, 52 px rows | egui pages: Dock, MenuBar, Clock, Personalize, Windows, System, About; no live desktop preview card. | Different information architecture. |
| Wallpapers | 4 generated pictures at **1280x720** (not 4K), plus 1 CSS gradient ("Frosted Zen"); canvas "live" layers (petals, stars, seeds) | **14 real photographs at 2560x1440** (`assets/wallpapers`, Pexels License, `photos.rs`) **plus 11 procedural styles** in `whirlpool-core/src/wallpaper.rs` (Mesh, Horizon, Vortex, Aurora, Topo, Grid, Dither, Tidal, Halftone, Ripple, Silk), rendered to BMP. No animated/live wallpaper. | The native photos are **higher resolution than the site's**. The site's "4K" claim is wrong (they are 720p). The native procedural presets are the gradient-like content. Neither has Shinkai/Ghibli/Sakura/Torii/Fuji art at 4K. |
| Chameleon palette | Samples the picture, publishes `--wp-*` | `palette.rs` (850 lines) extracts a palette and tints quick settings. | Roughly at parity for quick settings; not wired to Dynamic Island accents or a Settings tint. |
| Version | `4.2.0-rc11` in `release.ts` | workspace `version = "4.2.0"`; `release.yml` overwrites it from the tag | n/a |

### Wallpaper sourcing notes (why nothing was swapped in this session)

- Studio Ghibli and Makoto Shinkai artwork is copyrighted. "Anime scenic" 4K from the web cannot be bundled in a public MIT repo and a signed binary. Original generated art (as the site did) or CC0 photographs are the options.
- Pexels (already the native source, see `ASSETS_LICENSES.md`) permits bundling. Live (video/canvas) wallpapers do not exist natively; `crates/whirlpool-core/src/wallpaper.rs` renders still BMPs, and Windows' desktop wallpaper API takes stills.

### Not done in this session, and why

No native code was written and **no v4.3 tag or release was published**. A "v4.3, full 1:1 overhaul" release would ship an `.exe` identical in behavior to rc11 and repeat the mismatch this audit found. The port is real work in four independent areas, each needing Windows to verify:

1. Charging: add `ChargingStyle::GlowEdge`, make it the default, drop Surge with a config migration (`surge` reads as `GlowEdge`), update the Settings list. Config part is testable on Linux; the Direct2D scene (`apps/dock/src/charge.rs`) is not.
2. Preview close: `×` hit-test, `WM_MBUTTONUP`, post `WM_CLOSE`, reflow, in `multi_window_view.rs`.
3. Quick settings: split tiles, WLAN scan/connect, paired-device list and connect, in `quick.rs`.
4. Island events: Wi-Fi/Bluetooth/HUD morph in `apps/dock`.

Suggested loop (matches Session 8): push a branch, run `captures.yml` / `dpi.yml` on the Windows runner, read the artifacts, iterate. Tag only when the captures show the behavior.

Security: a personal access token was pasted into chat again. Revoke it and use a fine-grained token with only this repo.
