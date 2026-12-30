// The stand-in app of `tests/electron.rs`: one window that shows index.html,
// as a file, which is how an Electron app shows its own pages. Its last two
// arguments are the folder for what Electron stores, which the test makes
// and removes, and an address the page can go to. The address is last:
// Electron starts nothing when any argument follows one.
const { app, BrowserWindow, Menu } = require('electron');
const path = require('path');

const [data, web] = process.argv.slice(-2);
app.setPath('userData', data);
// No menu bar: the page is all the window has.
Menu.setApplicationMenu(null);
app.whenReady().then(() => {
  const window = new BrowserWindow({
    x: 40, y: 40, width: 640, height: 480, title: 'offhand electron',
  });
  window.loadFile(path.join(__dirname, 'index.html'), { query: { web } });
});
app.on('window-all-closed', () => app.quit());
