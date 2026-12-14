import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const directory = mkdtempSync(join(tmpdir(), 'birthday-bash-e2e-'));

try {
  // Use starter assets from the checkout. Use the stub pose detector in browser tests.
  const assets = join(directory, 'assets');
  mkdirSync(assets);
  for (const name of ['backdrops', 'motion', 'music', 'props']) {
    symlinkSync(resolve('../assets', name), join(assets, name), 'dir');
  }

  const server = spawn(
    '../target/debug/birthday-bash',
    [
      '--port',
      '0',
      '--assets-dir',
      assets,
      '--no-pin',
      '--data-dir',
      join(directory, 'data'),
    ],
    { stdio: 'inherit' },
  );
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.on(signal, () => server.kill(signal));
  }
  const [code] = await once(server, 'exit');
  process.exitCode = code ?? 0;
} finally {
  rmSync(directory, { recursive: true, force: true });
}
