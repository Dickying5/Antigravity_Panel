<div align="center">

<a href="https://dickying5.github.io/Antigravity_Panel/">
  <img src="docs/site/og.png" alt="Antigravity Panel：AGY 多账号一键切换" width="820">
</a>

# Antigravity Panel

**从 Windows 托盘一键切换 Antigravity 账号，随时查看额度。**

[![Latest release](https://img.shields.io/github/v/release/Dickying5/Antigravity_Panel?style=flat-square&label=release&color=f5b83d)](https://github.com/Dickying5/Antigravity_Panel/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Dickying5/Antigravity_Panel/total?style=flat-square&color=4c8bf5)](https://github.com/Dickying5/Antigravity_Panel/releases)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=flat-square)](#下载安装)
[![Built with Tauri](https://img.shields.io/badge/Tauri%202-Rust-24c8db?style=flat-square)](https://tauri.app)
[![License: MIT](https://img.shields.io/github/license/Dickying5/Antigravity_Panel?style=flat-square&color=8a8f98)](LICENSE)

[**⬇ 下载 Windows 版**](https://github.com/Dickying5/Antigravity_Panel/releases/latest/download/Antigravity_Panel_Setup.exe)
&nbsp;·&nbsp; [官网](https://dickying5.github.io/Antigravity_Panel/)
&nbsp;·&nbsp; [在线试用](https://dickying5.github.io/Antigravity_Panel/playground/?lang=zh-CN)
&nbsp;·&nbsp; [演示片](https://dickying5.github.io/Antigravity_Panel/showcase/index.html)
&nbsp;·&nbsp; [English](README.en.md)

</div>

> [!NOTE]
> 非 Google 官方软件，与 Google 无关联。登录和额度功能依赖本机已安装的 Antigravity。

## 功能

| | |
| --- | --- |
| **一键切换账号** | 已保存的账号排成一列，点一下就切过去。会话失效时，在 Antigravity 里重新登录即可。 |
| **`Alt` + `A` 随叫随到** | 快捷键呼出面板，再按一次收起。组合键可以改成你顺手的。 |
| **额度一眼看清** | 每个账号的 5 小时和每周额度并排显示，快用完时变黄、变红。 |
| **通过官方 CLI 查额度** | 手动查询 Gemini 的 5 小时和每周额度；账号行只显示已确认归属的上次结果。 |
| **登录快照只存本机** | 保存的登录快照由 Windows DPAPI 加密，留在你的电脑上。 |
| **安静地待在托盘** | 用 Rust 编写。面板打开时才创建 WebView2，关闭即释放，托盘程序继续运行。可选开机自启。 |

不想先安装？[在线试用](https://dickying5.github.io/Antigravity_Panel/playground/?lang=zh-CN)是真实的面板界面，只用虚构账号，不接触你的任何登录或数据。

## 下载安装

1. 从 [Releases → Latest](https://github.com/Dickying5/Antigravity_Panel/releases/latest) 下载 **`Antigravity_Panel_Setup.exe`**。
2. 运行安装包，选择 English 或简体中文。之后可在 **Settings… → Language**（中文模式）或 **设置… → 语言**（英文模式）切换。应用按当前用户安装。
3. 在 Antigravity 中登录，然后在面板点击 **+ Add current Antigravity account**。
4. 添加更多账号：在 Antigravity 里换号登录，再打开面板右上角 `···` → **Manage accounts…** → **+ 保存当前登录**。

**系统要求：** Windows 10 / 11 x64 和 Microsoft Edge WebView2 Runtime。

主面板在两种语言模式下均使用英文；设置和账号管理页使用所选语言（语言切换入口除外）。

## 使用

- **打开面板：** 点击托盘图标，或按 `Alt` + `A`。
- **切换账号：** 在列表里点一下目标账号。
- **移动面板：** 拖动标题栏，可跨屏吸附。
- **固定面板：** 不想失焦就收起时，在 **Settings…** 里开启「固定面板」。面板持续显示时也会持续渲染。
- **更多选项：** 面板右上角 `···` 菜单里有 **Refresh quotas**（刷新额度）、**Manage accounts…**（管理账号）和 **Settings…**（设置）。

**额度同步**需要 Windows 上的 [Antigravity CLI](https://antigravity.google/docs/cli/getting-started/) `1.5.24` 或更新版本。点击 **Refresh quotas** 或开启「对话后自动同步额度」（默认开启，基于 Windows 内核目录事件 + 25 秒防抖与 3 分钟冷却，空闲零轮询）时，面板会在后台静默运行一次 `agy --log-file <temp> usage --json`，从同一次 CLI 执行中同时取得 Gemini 5 小时/周额度与实际认证账号邮箱，仅按邮箱匹配更新并保存对应账号行，立即生效且不修改其他账号。切号逻辑不变。

## 更新

绑定了发布仓库的正式版会在启动时向 GitHub 静默检查一次，也可以在 **Settings…** 里点「检查更新」。只有发现版本号更高且附带安装包的正式版时才会提示更新。点击「更新」会在浏览器中打开安装包下载，**软件不会自动运行下载的文件**。

Antigravity 更新后可能影响登录和额度功能。遇到兼容问题时，请先查看 [发布说明](https://github.com/Dickying5/Antigravity_Panel/releases)。

## 隐私与数据

- 账号配置和加密凭据保存在 `%USERPROFILE%\.agy-accounts`，不在源码或安装包中。
- 后台更新检查不发送任何账号或登录数据。
- 公开构建不附带第三方 OAuth 客户端凭据。会话失效时，请先在 Antigravity 重新登录，再同步账号。
- 提交 Issue 附截图或日志时，请遮挡邮箱、凭据等个人信息。

## 从源码构建

<details>
<summary>环境要求与构建命令</summary>

<br>

需要 Windows x64，以及：

- Node.js 24
- Rust stable（MSVC 工具链）
- Visual Studio Build Tools：「使用 C++ 的桌面开发」和 Windows SDK

```powershell
npm ci --include=dev
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
npm run build:installer
```

安装包输出到 `dist/Antigravity_Panel_Setup.exe`，旁边附 `SHA256SUMS.txt`。未指定发布仓库的本地构建不会联网检查更新。开发调试用 `npm run dev`。

发布流程见 [RELEASING.md](RELEASING.md)。

</details>

## 许可

- 项目代码：[MIT](LICENSE)
- Geist、Geist Mono 字体：[SIL Open Font License 1.1](src/assets/fonts/OFL.txt)
- 内置的 Noto Sans SC 中文子集：[SIL Open Font License 1.1](src/assets/fonts/OFL-NotoSansSC.txt)，本地加载，不请求在线字体

Antigravity 图标仅用于标识所支持的应用。
