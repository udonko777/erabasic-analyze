import { defineConfig } from 'tsdown';

export default defineConfig({
  entry: ['src/extension.ts'],
  // VS Code loads extensions as CommonJS in a Node.js extension host.
  format: 'cjs',
  platform: 'node',
  deps: {
    // Provided by the extension host at runtime.
    neverBundle: ['vscode'],
    // Bundle everything else (vscode-languageclient) so no node_modules ship.
    alwaysBundle: [/.*/],
  },
  sourcemap: true,
  dts: false,
});
