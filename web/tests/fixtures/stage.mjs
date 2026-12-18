import { spawn } from 'node:child_process';
import { access, mkdir, mkdtemp, rm, symlink } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { test as base } from '@playwright/test';

const root = fileURLToPath(new URL('../../../', import.meta.url));

export const test = base.extend({
  stagePin: [false, { option: true }],
  stagePoseModel: [false, { option: true }],
  stage: async ({ stagePin, stagePoseModel }, use, testInfo) => {
    const model = join(root, 'assets', 'drawn_humanoid_pose.onnx');
    if (stagePoseModel) {
      try {
        await access(model);
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        testInfo.skip(true, 'Requires the trained pose model in assets/.');
      }
    }
    const directory = await mkdtemp(join(tmpdir(), 'birthday-bash-e2e-'));
    try {
      // Use the stub pose detector unless the test asks for the trained model.
      const assets = join(directory, 'assets');
      await mkdir(assets);
      await Promise.all(
        ['backdrops', 'motion', 'music', 'props'].map((name) =>
          symlink(join(root, 'assets', name), join(assets, name), 'dir'),
        ),
      );
      if (stagePoseModel)
        await symlink(model, join(assets, 'drawn_humanoid_pose.onnx'), 'file');
      const server = spawn(
        join(root, 'target/debug/birthday-bash'),
        [
          '--port',
          '0',
          '--assets-dir',
          assets,
          '--data-dir',
          join(directory, 'data'),
          ...(stagePin ? [] : ['--no-pin']),
        ],
        { stdio: ['ignore', 'pipe', 'pipe'] },
      );
      const closed = new Promise((resolve) => server.once('close', resolve));
      const lines = createInterface({ input: server.stdout });
      let diagnostics = '';
      server.stderr.setEncoding('utf8');
      server.stderr.on('data', (chunk) => {
        diagnostics = (diagnostics + chunk).slice(-4096);
      });

      try {
        const stage = await new Promise((resolve, reject) => {
          const fail = (message) =>
            reject(
              new Error(
                [
                  message,
                  diagnostics,
                  'Allow Playwright to start a local HTTP server on 127.0.0.1 and launch its browser.',
                ]
                  .filter(Boolean)
                  .join('\n'),
              ),
            );
          server.once('error', (error) => fail(error.message));
          void closed.then((code) =>
            fail(`Stage server stopped (code ${code}).`),
          );
          AbortSignal.timeout(15_000).addEventListener(
            'abort',
            () => fail('The Stage server did not start in 15 seconds.'),
            { once: true },
          );
          lines.on('line', (line) => {
            const match =
              /^Host\s+\(\/host\): (http:\/\/127\.0\.0\.1:\d+)\/host \(PIN(?:: (\d{4})| disabled)\)$/.exec(
                line,
              );
            if (match) resolve({ url: match[1], pin: match[2] });
          });
        });
        await use(stage);
      } finally {
        server.kill();
        await closed;
        lines.close();
      }
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
  baseURL: async ({ stage }, use) => {
    await use(stage.url);
  },
});

export { expect } from '@playwright/test';
