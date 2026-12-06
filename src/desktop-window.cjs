'use strict';
const path = require('node:path');
const { readFile } = require('node:fs/promises');
const { BrowserWindow, WebContentsView, ipcMain, protocol } = require('electron');
const { PALISADE_ORIGIN } = require('./security-policy.cjs');
protocol.registerSchemesAsPrivileged([{ scheme: 'palisade-controls', privileges: { standard: true, secure: true } }]);
const CONTROLS_URL = 'palisade-controls://app/window-chrome.html';
const installedSessions = new WeakSet();
function installControlsProtocol(session) {
  if (installedSessions.has(session)) return;
  installedSessions.add(session);
  const types = { '/window-chrome.html': 'text/html', '/window-chrome.css': 'text/css', '/window-chrome.js': 'text/javascript', '/assist-picker.html': 'text/html', '/assist-picker.css': 'text/css', '/assist-picker.js': 'text/javascript', '/assist-provider.html': 'text/html', '/assist-input.html': 'text/html' };
  session.protocol.handle('palisade-controls', async (request) => {
    const url = new URL(request.url);
    const type = types[url.pathname];
    if (request.method !== 'GET' || url.host !== 'app' || url.username || url.password || url.search || !type) {
      return new Response(null, { status: 404 });
    }
    try {
      return new Response(await readFile(path.join(__dirname, url.pathname.slice(1))), {
        headers: { 'Content-Type': type + '; charset=utf-8', 'X-Content-Type-Options': 'nosniff', 'Cache-Control': 'no-store' },
      });
    } catch { return new Response(null, { status: 404 }); }
  });
}
const CONTROLS_WIDTH = 136;
const CONTROLS_HEIGHT = 32;
const CONTROLS_STRIP_HEIGHT = 36;
const CONTROLS_RIGHT_INSET = 18;
const CONTROL_CHANNEL = 'palisade:window-control';
const STATE_CHANNEL = 'palisade:window-state';
const SECURE_WEB_PREFERENCES = Object.freeze({
  sandbox: true, contextIsolation: true, nodeIntegration: false,
  nodeIntegrationInWorker: false, webSecurity: true, allowRunningInsecureContent: false,
  webviewTag: false, spellcheck: false, devTools: false,
});

function lockLocalContents(contents) {
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
  contents.on('will-navigate', (event) => event.preventDefault());
  contents.on('will-redirect', (event) => event.preventDefault());
  contents.session.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  contents.session.setPermissionCheckHandler(() => false);
  contents.session.setDevicePermissionHandler(() => false);
}

function createDesktopWindow({ partition, icon, nativeAssist = false, nativeCapture = false, onSettings = () => ({}), onDeviceAction = () => {}, onMediaSettings = () => {} }) {
  const window = new BrowserWindow({
    title: 'Palisade', width: 1240, height: 780, minWidth: 640, minHeight: 440,
    backgroundColor: '#0d0f14', icon, show: false, autoHideMenuBar: true,
    frame: false, titleBarStyle: 'hidden',
    webPreferences: { ...SECURE_WEB_PREFERENCES, partition: 'palisade-window-chrome', javascript: false },
  });
  const view = new WebContentsView({ webPreferences: {
    ...SECURE_WEB_PREFERENCES, partition, javascript: true, backgroundThrottling: false,
    preload: path.join(__dirname, nativeAssist && nativeCapture ? 'assist/hosted-preload.cjs' : 'chat-notifications-preload.cjs'),
    additionalArguments: nativeAssist === true ? ['--palisade-assist-native', '--palisade-assist-native-origin=' + PALISADE_ORIGIN] : [],
  } });
  const controls = new WebContentsView({ webPreferences: {
    ...SECURE_WEB_PREFERENCES, partition: 'palisade-window-controls', javascript: true,
    preload: path.join(__dirname, 'window-controls-preload.cjs'),
  } });
  view.setBackgroundColor('#0d0f14');
  controls.setBackgroundColor('#00000000');
  window.contentView.addChildView(view);
  window.contentView.addChildView(controls);
  const controlsUrl = CONTROLS_URL;
  installControlsProtocol(window.webContents.session);
  installControlsProtocol(controls.webContents.session);
  let settingsOpen = false;
  const layout = () => {
    const [width, height] = window.getContentSize();
    // Reserve desktop controls space independently of the hosted app layout.
    const top = window.isFullScreen() ? 0 : CONTROLS_STRIP_HEIGHT;
    view.setBounds({ x: 0, y: top, width, height: Math.max(0, height - top) });
    const panelWidth = settingsOpen ? Math.min(920, width - 32) : CONTROLS_WIDTH;
    controls.setBounds({ x: Math.max(0, width - panelWidth - CONTROLS_RIGHT_INSET), y: 4, width: panelWidth, height: settingsOpen ? Math.max(0, height - 8) : CONTROLS_HEIGHT });
    controls.setVisible(!window.isFullScreen() || settingsOpen);
  };
  const publishState = (openTo, returnToApp = false) => {
    if (!controls.webContents.isDestroyed()) controls.webContents.send(STATE_CHANNEL, { ...onSettings(window),
      maximized: window.isMaximized(), settingsOpen, returnToApp, settingsOpenTo: ['general', 'permissions', 'keybinds', 'updates', 'whats-new', 'about', 'account'].includes(openTo) ? openTo : '' });
  };
  const onControl = (event, action) => {
    // No commands are accepted from the remote page, subframes, or a navigated local view.
    if (window.isDestroyed() || event.sender !== controls.webContents ||
        event.senderFrame !== controls.webContents.mainFrame || event.senderFrame?.url !== controlsUrl ||
        controls.webContents.getURL() !== controlsUrl) return;
    if (action === 'settings') { settingsOpen = !settingsOpen; layout(); publishState('', !settingsOpen && window.isFullScreen()); if (!settingsOpen && window.isFullScreen()) view.webContents.focus(); }
    else if (action === 'back-to-palisade') { settingsOpen = false; layout(); publishState('', true); view.webContents.focus(); }
    else if (['tray-on', 'tray-off', 'login-on', 'login-off', 'notification-test', 'updates', 'notification-settings',
      'microphone-settings', 'copy-diagnostics', 'reload-client', 'help-guide', 'help-issues', 'check-updates', 'update-download', 'update-restart',
      'update-cancel', 'update-snooze', 'update-resume', 'update-auto-check-on', 'update-auto-check-off',
      'update-auto-download-on', 'update-auto-download-off', 'update-install-on-quit-on', 'update-install-on-quit-off'].includes(action)) {
      onDeviceAction(action); publishState();
    }
    else if (action === 'minimize') window.minimize();
    else if (action === 'maximize') {
      if (window.isMaximized()) window.unmaximize(); else window.maximize();
    } else if (action === 'close') window.close();
  };
  ipcMain.on(CONTROL_CHANNEL, onControl);
  const mediaControl = (event, value) => {
    if (window.isDestroyed() || event.sender !== controls.webContents || event.senderFrame !== controls.webContents.mainFrame ||
        event.senderFrame?.url !== controlsUrl || controls.webContents.getURL() !== controlsUrl) return;
    onMediaSettings(value); publishState();
  };
  ipcMain.on('palisade:media-settings', mediaControl);
  controls.webContents.on('did-finish-load', publishState);
  window.on('maximize', publishState);
  window.on('unmaximize', publishState);
  layout();
  window.on('resize', layout);
  window.on('enter-full-screen', layout);
  window.on('leave-full-screen', layout);
  window.on('closed', () => {
    ipcMain.removeListener(CONTROL_CHANNEL, onControl);
    ipcMain.removeListener('palisade:media-settings', mediaControl);
    for (const child of [view, controls]) if (!child.webContents.isDestroyed()) child.webContents.close();
  });
  lockLocalContents(window.webContents);
  lockLocalContents(controls.webContents);
  // Only the local empty strip is draggable; hosted page elements remain interactive.
  void window.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent('<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src &#39;none&#39;; style-src &#39;unsafe-inline&#39;"><style>html{margin:0;width:100%;height:36px;background:#0d0f14}body{margin:0;width:calc(100% - ' + (CONTROLS_WIDTH + CONTROLS_RIGHT_INSET) + 'px);height:36px;app-region:drag;-webkit-app-region:drag}</style>'));
  void controls.webContents.loadURL(controlsUrl);
  return { window, contents: view.webContents, refreshSettings: publishState,
    showSettings: (section) => { settingsOpen = true; layout(); publishState(section); controls.webContents.focus(); } };
}
module.exports = { createDesktopWindow, CONTROLS_WIDTH, CONTROLS_HEIGHT, installControlsProtocol };
