import { readFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const readJson = (path) =>
  JSON.parse(readFileSync(new URL(path, root), 'utf8'));
const { packages } = readJson('package-lock.json');
const problems = [];

for (const [path, { version, optional }] of Object.entries(packages)) {
  if (!path) continue;

  try {
    const installed = readJson(`${path}/package.json`).version;
    if (installed !== version) {
      problems.push(`${path} needs ${version}, found ${installed}`);
    }
  } catch (error) {
    if (error.code === 'ENOENT') {
      if (!optional) problems.push(`${path} is missing`);
    } else {
      throw error;
    }
  }
}

if (problems.length) {
  process.stderr.write(
    [
      'Web dependencies differ from the lockfile.',
      ...problems,
      'Run npm --prefix web ci from the repo root.\n',
    ].join('\n'),
  );
  process.exitCode = 1;
}
