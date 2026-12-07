# Antigravity Panel 维护约定

- 只维护和发布当前目录的液态玻璃正式版 Antigravity_Panel，不另建简化版或其他变体。
- 新界面复用主面板的液态玻璃材质：以 `src/styles.css` 的 `.glass-surface` 和 `src/glass.js` 的玻璃渲染为基准，保持同一套折射、雾化和边缘光。不要另做一套近似风格，也不要给新界面加独立的桌面截取轮询。
- 保留按需 WebView2 生命周期：打开面板才创建，关闭时销毁并释放玻璃缓存。不要为了新界面或更新提示让 WebView2 常驻。
