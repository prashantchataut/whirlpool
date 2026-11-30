# v4.3 work in progress: captures of the running native app

These are real frames from `whirlpool.exe` on a GitHub `windows-latest` runner (Screenshots workflow, run 46425102005,
`only=v4.3`). The runner desktop is 1024x768, not 1440x900. Nothing here is a render or a mock-up.

| File | Shows | Caveat |
| --- | --- | --- |
| `43-settings-scroll07` | Settings, Personalize: real photographs (Sakura Serenity, Fuji Blossom Dawn, Torii Mist, Summer Meadow, Twilight Peaks, Rain Window) | Settings window layout is still the old one, not the Mica redesign. Summer Meadow and Twilight Peaks are Pexels photographs, not Ghibli/Shinkai art. No live layer. |
| `43-settings-scroll05` | Charging style list: Glow Edge, Aurora (Surge removed) | |
| `43-quick-settings-split-pills` | Quick settings with Wi-Fi and Bluetooth split pills and chevrons | Runner has no radios, so the tiles read "Not available". Panel is dark glass over the blurred screen; it is not tinted per wallpaper. |
| `43-quick-settings-wifi-page`, `...bluetooth-page` | Inline pickers opened from the chevron | **Sample data** (`WHIRLPOOL_DEMO_DEVICES=1`: Sakura_5G, AirPods Pro, ...). No battery percentages: Windows has no public API for them here. A stray Windows dialog from the runner is visible behind the panel. |
| `43-wifi-connected-hud`, `43-bluetooth-connected-hud` | Island pill: "Connected to Sakura_5G", "AirPods Pro connected" | Triggered by `--hud wifi-name` / `bluetooth-name` preview hooks with fixed text. The real Wi-Fi path (SSID from Windows, also on network switches) compiles and is wired but was not exercised on the runner (no Wi-Fi). Bluetooth device connect/disconnect events are not wired. |
| `43-taskbar-hover-51` | Three Notepad instances, each preview card with a top-right x | Real run on the runner. |

Not captured, because it did not appear in the frames: the Glow Edge and Aurora charging animations (`--hud charge 0|1`).
Cause not yet found. Do not treat charging as verified.
