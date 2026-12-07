import { cpSync, readFileSync, writeFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const within = (path) => new URL(path, root);
const destination = 'docs/playground/';

for (const item of ['app.js', 'glass.js', 'i18n.js', 'fonts.css', 'styles.css', 'assets']) {
  cpSync(within(`src/${item}`), within(destination + item), { recursive: true });
}

const body = `<body>
  <canvas id="demoBackground" aria-hidden="true"></canvas>
  <div id="demoControls" class="demo-controls">
    <button id="demoOpen" type="button" data-en="Show panel" data-zh="显示面板">显示面板</button>
    <button id="demoRunning" type="button">模拟 AGY 退出</button>
    <button id="demoShift" type="button" data-en="Move the light" data-zh="移动光源">移动光源</button>
    <button id="demoReset" type="button" data-en="Reset demo" data-zh="重置演示">重置演示</button>
  </div>`;
const html = readFileSync(within('src/index.html'), 'utf8')
  .replace('<title>Antigravity</title>', '<title>Antigravity_Panel · Playground</title><meta name="robots" content="noindex">')
  .replace('</head>', '  <link rel="stylesheet" href="./sandbox.css?v=2">\n</head>')
  .replace('<body>', body)
  .replace('<script type="module" src="./app.js"></script>', '<script src="./sandbox.js?v=2"></script>\n  <script type="module" src="./app.js"></script>');
writeFileSync(within(destination + 'index.html'), html);
