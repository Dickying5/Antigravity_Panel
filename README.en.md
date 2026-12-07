<div align="center">

<a href="https://dickying5.github.io/Antigravity_Panel/en/">
  <img src="docs/site/og-en.png" alt="Antigravity Panel: switch Antigravity accounts in one click" width="820">
</a>

# Antigravity Panel

**Switch Antigravity accounts from the Windows tray in one click, and keep an eye on your quota.**

[![Latest release](https://img.shields.io/github/v/release/Dickying5/Antigravity_Panel?style=flat-square&label=release&color=f5b83d)](https://github.com/Dickying5/Antigravity_Panel/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Dickying5/Antigravity_Panel/total?style=flat-square&color=4c8bf5)](https://github.com/Dickying5/Antigravity_Panel/releases)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=flat-square)](#download)
[![Built with Tauri](https://img.shields.io/badge/Tauri%202-Rust-24c8db?style=flat-square)](https://tauri.app)
[![License: MIT](https://img.shields.io/github/license/Dickying5/Antigravity_Panel?style=flat-square&color=8a8f98)](LICENSE)

[**⬇ Download for Windows**](https://github.com/Dickying5/Antigravity_Panel/releases/latest/download/Antigravity_Panel_Setup.exe)
&nbsp;·&nbsp; [Website](https://dickying5.github.io/Antigravity_Panel/en/)
&nbsp;·&nbsp; [Try it online](https://dickying5.github.io/Antigravity_Panel/playground/?lang=en)
&nbsp;·&nbsp; [Product film](https://dickying5.github.io/Antigravity_Panel/showcase/index-en.html)
&nbsp;·&nbsp; [简体中文](README.md)

</div>

> [!NOTE]
> Unofficial. Not affiliated with Google. Sign-in and quota features rely on the Antigravity app installed on your PC.

## Features

| | |
| --- | --- |
| **One-click switching** | Your saved accounts in one list; click one to switch. If its session has expired, sign in again in Antigravity. |
| **`Alt` + `A`, always at hand** | The hotkey opens the panel; press it again to hide it. Change the combination to whatever suits you. |
| **Quota at a glance** | Each account's 5-hour and weekly quotas side by side, turning yellow, then red, as they run low. |
| **Quota via the official CLI** | Check Gemini's 5-hour and weekly limits on demand. Account rows show the last result with a confirmed owner. |
| **Local credential storage** | Saved login snapshots stay on your PC, encrypted with Windows DPAPI. |
| **Quiet in the tray** | Built in Rust. WebView2 is created only while the panel is open and released when it closes; the tray app keeps running. Start with Windows is optional. |

Not ready to install? The [online playground](https://dickying5.github.io/Antigravity_Panel/playground/?lang=en) is the real panel UI with fictional accounts. It never touches your sign-in or data.

## Download

1. Download **`Antigravity_Panel_Setup.exe`** from [Releases → Latest](https://github.com/Dickying5/Antigravity_Panel/releases/latest).
2. Run the installer and choose English or Simplified Chinese. To change languages later, use **设置… → 语言** in English mode or **Settings… → Language** in Chinese mode. The app installs for the current Windows user.
3. Sign in to Antigravity, then click **+ Add current Antigravity account** in the panel.
4. To add more accounts, sign in to the next one in Antigravity, then open the `···` menu → **Manage accounts…** → **+ Capture current login**.

**Requirements:** Windows 10 / 11 x64 and the Microsoft Edge WebView2 Runtime.

The main panel stays in English in both modes. Settings and account management follow the selected language, except for the language-switching labels.

## Usage

- **Open the panel:** click the tray icon or press `Alt` + `A`.
- **Switch accounts:** click an account in the list.
- **Move the panel:** drag the title bar; it snaps across monitors.
- **Pin the panel:** turn on **Pin panel** in settings to keep it open when it loses focus. A pinned panel keeps rendering while it is visible.
- **More:** the `···` menu at the top right has **Refresh quotas**, **Manage accounts…**, and **设置…** (Settings in English mode).

**Quota sync** requires the [Antigravity CLI](https://antigravity.google/docs/cli/getting-started/) `1.5.24` or later on Windows. Either on clicking **Refresh quotas** or automatically after chat activity (enabled by default via zero-polling Windows directory notifications with a 25-second debounce and 3-minute cooldown), the panel runs a single headless `agy --log-file <temp> usage --json` command, captures both the Gemini 5-hour/weekly quotas and the exact authenticated email from that same CLI run, and updates only the matching saved account row. Desktop account switching is unchanged.

## Updates

Release builds check GitHub once at startup, silently. You can also click **Check for updates** in Settings. The app only offers a newer stable release that has an installer. **Update** opens the installer download in your browser; **the app never runs downloaded files by itself.**

Antigravity updates can affect sign-in and quota features. If you run into compatibility issues, check the [release notes](https://github.com/Dickying5/Antigravity_Panel/releases).

## Privacy

- Account settings and encrypted credentials live in `%USERPROFILE%\.agy-accounts`, never in the source or the installer.
- The background update check sends no account or sign-in data.
- Public builds ship no third-party OAuth client credentials. If a session has expired, sign in again in Antigravity, then sync the account.
- When attaching screenshots or logs to an issue, mask email addresses, credentials and other personal details.

## Build from source

<details>
<summary>Requirements and commands</summary>

<br>

Windows x64 with:

- Node.js 24
- Rust stable (MSVC toolchain)
- Visual Studio Build Tools: *Desktop development with C++* and the Windows SDK

```powershell
npm ci --include=dev
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
npm run build:installer
```

The installer is written to `dist/Antigravity_Panel_Setup.exe`, next to `SHA256SUMS.txt`. Local builds without a release repository never check for updates. Use `npm run dev` for development.

See [RELEASING.md](RELEASING.md) for the release process.

</details>

## License

- Project code: [MIT](LICENSE)
- Geist and Geist Mono: [SIL Open Font License 1.1](src/assets/fonts/OFL.txt)
- Bundled Noto Sans SC subset: [SIL Open Font License 1.1](src/assets/fonts/OFL-NotoSansSC.txt), loaded locally with no online font requests

The Antigravity icon only identifies the supported application.
