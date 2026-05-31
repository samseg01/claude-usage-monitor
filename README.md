<div align="center">

# claude-usage-monitor

**See how much of your Claude (Pro/Max) subscription you've used — right in the Windows tray.**

The same percentages as Claude Code's `/usage`, in a discreet widget that lives next to the clock.

English · [Português](README.pt-BR.md)

![claude-usage-monitor](docs/screenshot.png)

[![Download for Windows](https://img.shields.io/badge/%E2%AC%87%20Download-Windows%20installer-2b2d31?style=for-the-badge)](https://github.com/samseg01/claude-usage-monitor/releases/latest)

</div>

---

## ✨ What it is

A lightweight, native tray widget that shows, in near real-time:

- 🟢 **Session (5 h)** — how much of the 5-hour window you've used
- 📅 **Week (7 d)** — how much of the weekly limit is gone
- ⏱️ **When each window resets**
- 🎯 A **tray icon** with the current % (green → amber → red as it gets tight)

No inference-token cost, no server, no telemetry. Everything runs on your machine.

## 📥 Install

1. Download the installer **`claude-usage-monitor_x.y.z_x64-setup.exe`** from the
   **[Releases](https://github.com/samseg01/claude-usage-monitor/releases/latest)** page.
2. Run it and follow the wizard — installs per-user, **no admin required**.
   - On the Windows SmartScreen prompt, click *More info → Run anyway* (the installer is unsigned).
   - If the **WebView2 Runtime** is missing, the installer downloads and installs it for you.
3. Open **claude-usage-monitor** from the Start menu. It lives in the **tray** (click to open the
   panel) and starts with Windows from then on.

To uninstall: *Settings → Apps → claude-usage-monitor → Uninstall*.

**Requirements:** Windows 10/11.

> If you use **Claude Code**, the app shows your usage automatically. If not, it shows a
> **"Sign in with Anthropic"** button so you log in once.

## 🔌 How it works

The app reads your credential (never storing it inside itself) in this order:

1. **Claude Code** — uses the login Claude Code already keeps on the machine.
2. **Own token** — stored in the Windows secure vault (Credential Manager).
3. **OAuth login** — if neither exists, you authorize once via the browser.

After that it's just a light, periodic call to the subscription usage endpoint.

## 🧩 Features

- Tray icon with the % drawn on it
- Corner flyout, *hide-on-blur* (hides when you click away) — pin it with `CLAUDE_USAGE_PIN=1`
- Single instance (launching again just focuses the existing window)
- Starts with Windows (autostart)
- Rate-limit resilient (backs off and keeps the last value on screen)

## 🛠️ For developers (build & run)

Rust workspace: `core` (lib) + `cli` + `app` (Tauri + React). Built with the **GNU/MinGW**
Rust toolchain on Windows (the `app.exe` needs `WebView2Loader.dll` beside it + the WebView2 Runtime).

```powershell
cd app
npm install
npm run tauri dev                       # dev mode (opens the window)
npm run tauri build -- --bundles nsis   # builds the installer in target/release/bundle/nsis/
```

## ⚠️ Disclaimer

**Unofficial** project, **not affiliated with Anthropic**. It uses an undocumented endpoint
(`/api/oauth/usage`) and reuses Claude Code's `client_id` — it may stop working at any time.
Built for personal use (your account, your data). Use at your own risk.

## 📄 License

MIT.
