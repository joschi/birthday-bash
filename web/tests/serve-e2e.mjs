import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const directory = mkdtempSync(join(tmpdir(), 'birthday-bash-e2e-'));

function reportPermissionRequirements() {
  process.stderr.write(
    'Playwright needs permission to start a local HTTP server on 127.0.0.1 and launch its browser. Run the test command with local network and browser access.\n',
  );
}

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
      ...(process.argv.includes('--pin') ? [] : ['--no-pin']),
      '--data-dir',
      join(directory, 'data'),
    ],
    { stdio: ['ignore', 'inherit', 'pipe'] },
  );
  let diagnostics = '';
  server.stderr.setEncoding('utf8');
  server.stderr.on('data', (chunk) => {
    process.stderr.write(chunk);
    diagnostics = (diagnostics + chunk).slice(-4096);
  });
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.on(signal, () => server.kill(signal));
  }
  const [code, signal] = await once(server, 'close');
  if (
    code &&
    /operation not permitted|permission denied|os error (1|13)\b/i.test(
      diagnostics,
    )
  ) {
    reportPermissionRequirements();
  }
  process.exitCode =
    code ?? (signal === 'SIGTERM' || signal === 'SIGINT' ? 0 : 1);
} catch (error) {
  if (error.code === 'EACCES' || error.code === 'EPERM') {
    reportPermissionRequirements();
  }
  throw error;
} finally {
  rmSync(directory, { recursive: true, force: true });
}
