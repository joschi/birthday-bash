import { spawn } from 'node:child_process';
import { constants } from 'node:fs';
import {
  access,
  mkdir,
  mkdtemp,
  rm,
  symlink,
  writeFile,
} from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { isAbsolute, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { test as base } from '@playwright/test';

const root = fileURLToPath(new URL('../../../', import.meta.url));

export const test = base.extend({
  stagePin: [false, { option: true }],
  stagePoseModel: [false, { option: true }],
  stage: async ({ stagePin, stagePoseModel }, use, testInfo) => {
    const model = resolve(
      root,
      process.env.BIRTHDAY_BASH_POSE_MODEL ?? 'assets/drawn_humanoid_pose.onnx',
    );
    if (stagePoseModel) {
      try {
        await access(model, constants.R_OK);
      } catch (error) {
        if (process.env.BIRTHDAY_BASH_REQUIRE_POSE_MODEL === '1') {
          throw new Error(`Cannot read the trained pose model at ${model}`, {
            cause: error,
          });
        }
        if (error.code !== 'ENOENT') throw error;
        testInfo.skip(
          true,
          'Requires a trained pose model. See scripts/pose/README.md.',
        );
      }
    }
    const binary =
      process.env.BIRTHDAY_BASH_STAGE_BINARY ??
      join(root, 'target/debug/birthday-bash');
    if (!isAbsolute(binary))
      throw new Error('BIRTHDAY_BASH_STAGE_BINARY must be an absolute path.');
    const capture = process.env.BIRTHDAY_BASH_STAGE_CAPTURE;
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
        binary,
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
        await use({
          ...stage,
          writeFrames: capture
            ? async (frames, framesPerSecond) => {
                await mkdir(capture, { recursive: true });
                for (const [index, frame] of frames.entries()) {
                  await writeFile(
                    join(capture, `${index}.png`),
                    Buffer.from(frame.split(',')[1], 'base64'),
                  );
                }
                await writeFile(
                  join(capture, 'frames.json'),
                  JSON.stringify({ framesPerSecond }),
                );
              }
            : undefined,
        });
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
