// Optional host measurement. Run only with a trusted, built Antimatter checkout.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

assert.equal(process.argv.length, 4, 'Usage: node scripts/uniscreen-reference.cjs ANTIMATTER OUTPUT');
const root = path.resolve(process.argv[2]);
const out = path.resolve(process.argv[3]);
const browser = process.env.CHROME || 'google-chrome';
const ui = path.join(root, 'lambda/ui');
const assets = path.join(root, 'dist-electron/renderer/assets');
const css = fs.readdirSync(assets).filter(name => /^chrome.*\.css$/.test(name));
assert.equal(css.length, 1, 'Build Antimatter first. Expected one chrome stylesheet.');
const styles = [path.join(assets, css[0]), path.join(ui, 'theme.css')];
const sheet = styles.map(file => fs.readFileSync(file, 'utf8')).join('\n');
const fixture = path.join(__dirname, 'uniscreen-reference.tsx');
const esbuild = require(path.join(root, 'node_modules/esbuild'));

// Supply the empty desk and catalogue without starting Electron or loading plugins.
async function exec_anomalous_uniscreen_reference_build(tmp) {
    const bundle = path.join(tmp, 'render.cjs');
    const result = await esbuild.build({
        absWorkingDir: root, platform: 'node', jsx: 'automatic', format: 'cjs', bundle: true,
        stdin: { resolveDir: ui, sourcefile: 'reference.tsx', loader: 'tsx', contents: fs.readFileSync(fixture, 'utf8') },
        outfile: bundle, metafile: true,
        plugins: [{ name: 'empty-desk', setup(build) {
            build.onResolve({ filter: /^(\.\.?)\/(lattice-state|registry)$/ }, args =>
                ({ namespace: 'fixture', path: path.basename(args.path) }));
            build.onLoad({ filter: /.*/, namespace: 'fixture' }, args => ({
                contents: args.path === 'lattice-state'
                    ? 'export const useLatticeStore=()=>globalThis.desktop_state; export const forgetStoredLattice=()=>{};'
                    : 'const list=[]; export const catalogue=()=>list; export const subscribeCatalogue=()=>()=>{};'
            }));
        } }]
    });
    const files = Object.keys(result.metafile.inputs)
        .filter(name => name.startsWith('lambda/') && name !== 'lambda/ui/reference.tsx');
    const hashes = {};
    for (const file of [...files.map(name => path.join(root, name)), ...styles, fixture]) {
        const name = file === fixture ? path.basename(file) : path.relative(root, file);
        hashes[name] = createHash('sha256').update(fs.readFileSync(file)).digest('hex');
    }
    global.window = {};
    const render = require(bundle).exec_anomalous_uniscreen_reference_scene;
    fs.mkdirSync(out, { recursive: true });
    const version = execFileSync(browser, ['--version'], { encoding: 'utf8' }).trim();
    for (const theme of ['dark', 'light']) {
        for (const scene of ['surface', 'palette', 'settings']) {
            const html = path.join(tmp, 'scene.html');
            const name = theme + '-' + scene + '.png';
            fs.writeFileSync(html, '<!doctype html><meta charset="utf-8"><style>' + sheet +
                '</style><body>' + render(theme, scene) + '</body>');
            const screenshot = path.join(tmp, name);
            execFileSync(browser, ['--headless', '--no-first-run', '--no-default-browser-check',
                '--disable-extensions', '--disable-sync', '--disable-background-networking',
                '--disable-component-update', '--no-proxy-server', '--host-resolver-rules=MAP * ~NOTFOUND',
                '--user-data-dir=' + path.join(tmp, 'profile'), '--disable-gpu', '--force-device-scale-factor=1',
                '--window-size=1024,768', '--hide-scrollbars', '--virtual-time-budget=750',
                '--screenshot=' + screenshot, pathToFileURL(html).href], { stdio: 'pipe', timeout: 60000 });
            fs.copyFileSync(screenshot, path.join(out, name));
            console.log(name);
        }
    }
    fs.writeFileSync(path.join(out, 'sources.json'), JSON.stringify({ version, hashes }, null, 2) + '\n');
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'uniscreen-reference-'));
exec_anomalous_uniscreen_reference_build(tmp).finally(() =>
    fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 3 }));
