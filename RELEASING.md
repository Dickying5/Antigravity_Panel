# 发布 / Releasing

## 首次建仓

1. 在 GitHub 创建空的公开仓库（建议名称 `Antigravity_Panel`），把本目录源码推到 `main`。提交前确认没有本机数据、OAuth 凭据、日志、私人截图、构建产物或证书私钥。
2. 官网由 GitHub Pages 从 **main → /docs** 直接部署（`.nojekyll`）。中英文入口是 `/Antigravity_Panel/` 和 `/Antigravity_Panel/en/`，下载按钮直连公开仓库的 Latest Release。修改桌面 UI 后，运行 `node scripts/sync-playground.mjs` 同步交互预览；电影页来自 Claude Demo Kit 的中英文 HTML，使用模拟数据。
3. 确认仓库允许 GitHub Actions。始终先审阅草稿 Release；尚未发布时官网的下载链接没有可下载的产物。

## 每次发布

1. 同步更新 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 和 `src-tauri/tauri.conf.json` 中的应用版本。创建与版本一致的 `vX.Y.Z` Git 标签。
2. 推送标签后，Windows 工作流校验版本、跑 Rust 单元测试、生成一个含中英文选择的 NSIS 安装包，并上传 **草稿** Release。工作流自动用当前仓库标识绑定更新检查，不需要个人访问令牌。
3. 用干净 Windows 用户测试首次安装、语言切换、覆盖安装、卸载、关窗释放 WebView2，以及与准备支持的 Antigravity 版本交互。再填写 Release notes 和已实测的 Antigravity 版本，并发布为 Latest。
4. 通过旧版 Settings 检查到新版本，核对官网直链和 SHA-256。即使只是重新打包，也不要替换已发布的安装包：旧客户端只提示版本号更高的稳定版。请递增补丁版本号，创建新标签并发布为 Latest。

也可在 **Actions → Windows release → Run workflow** 选择 `main` 验证测试与安装包构建。手动运行不打标签，也不会创建 Release。

本地可用 `npm run build:installer -- -Repository OWNER/REPO` 手动绑定未来的公开仓库。GitHub Releases 的稳定附件名始终是 `Antigravity_Panel_Setup.exe`；版本放在 Release 标签和安装包元数据里。当前是浏览器下载安装、人工确认安装，不是后台自动更新。Windows Authenticode 签名和签名自动更新属于后续独立工作；不要把签名私钥放进仓库。
