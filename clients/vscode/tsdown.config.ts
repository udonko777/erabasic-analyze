import license from 'rollup-plugin-license';
import { defineConfig } from 'tsdown';

export default defineConfig({
  // The worker runs in its own thread, so it is loaded from a separate file (see legacy/declaration.ts).
  entry: { extension: 'src/extension.ts', declarationWorker: 'src/legacy/declarationWorker.ts' },
  // VS Code loads extensions as CommonJS in a Node.js extension host.
  format: 'cjs',
  platform: 'node',
  deps: {
    // Provided by the extension host at runtime.
    neverBundle: ['vscode'],
    // Bundle everything else (vscode-languageclient, iconv-lite) so no node_modules ship.
    alwaysBundle: [/.*/],
  },
  sourcemap: true,
  dts: false,
  plugins: [
    // License texts of exactly the npm packages that end up in the bundle, shipped in the VSIX.
    license({
      thirdParty: {
        includePrivate: false,
        allow: {
          // BlueOak-1.0.0: minimatch.
          test: '(MIT OR Apache-2.0 OR ISC OR BSD-2-Clause OR BSD-3-Clause OR BlueOak-1.0.0)',
          failOnUnlicensed: true,
          failOnViolation: true,
        },
        output: {
          file: 'dist/THIRD-PARTY-LICENSES.txt',
          template(dependencies) {
            const rule = '-'.repeat(80);
            const header = [
              '='.repeat(80),
              'npm packages bundled into dist/*.cjs',
              '='.repeat(80),
            ].join('\n');
            const entries = dependencies.map((dep) =>
              [
                rule,
                `${dep.name} ${dep.version}`,
                `License: ${dep.license}`,
                '',
                dep.licenseText?.trim() ?? '(no license text found in the package)',
              ].join('\n'),
            );
            return `${[header, ...entries].join('\n\n')}\n`;
          },
        },
      },
    }),
  ],
});
