// Compiled only by uniscreen-reference.cjs, with Antimatter's UI as the import root.
import { renderToStaticMarkup } from 'react-dom/server';
import { Bar } from './Bar';
import { Palette } from './Palette';
import { Settings } from './Settings';
import { Background } from './Background';
import { publishShell } from './shell';
import { DEFAULT_KEYS } from '../core/keys';

const idle = () => {};
const lattice = { version: 1, id: 'demo', name: 'Geometry', root: { kind: 'field', id: 'root', placements: [] } };
const context = { lattice, selected: 'root', canUndo: false, canRedo: false, arrangements: 1 };
globalThis.desktop_state = { ...context, dispatch: idle, undo: idle, redo: idle };

export function exec_anomalous_uniscreen_reference_scene(theme, scene) {
    const settingsOpen = scene === 'settings';
    publishShell({ layer: 'desktop', theme, motion: 'still', selected: 'root', settingsOpen,
        homeHeld: false, staged: false, snapMode: false, pinned: () => false });
    return renderToStaticMarkup(
        <div className="lambda flex h-screen w-screen flex-col overflow-hidden"
             data-lambda-theme={theme} data-lambda-motion="still">
            <Bar chrome />
            <main className="relative min-h-0 flex-1" style={{ isolation: 'isolate' }}>
                <Background />
                <Settings open={settingsOpen} onClose={idle} theme={theme} onTheme={idle}
                    motion="still" onMotion={idle} snapMode={false} onSnapMode={idle}
                    developer={false} onDeveloper={idle} keymap={DEFAULT_KEYS}
                    onKeymap={idle} onLegacy={idle} />
                <Palette open={scene === 'palette'} context={context} onCommand={idle}
                    onClose={idle} onPlaceAtom={idle} />
            </main>
        </div>
    );
}
