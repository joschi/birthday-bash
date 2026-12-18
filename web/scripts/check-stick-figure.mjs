import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  accessSync,
  constants,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const web = join(root, 'web');
const model = resolve(
  root,
  process.env.BIRTHDAY_BASH_POSE_MODEL ?? 'assets/drawn_humanoid_pose.onnx',
);

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: 'inherit', ...options });
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw new Error(`${command} failed (${result.signal ?? result.status}).`);
}

function git(...args) {
  return execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
}

function build(checkout) {
  const target = join(checkout, 'target');
  const env = { ...process.env };
  delete env.CARGO_BUILD_BUILD_DIR;
  run('npm', ['run', 'build'], { cwd: join(checkout, 'web') });
  run('cargo', ['build', '--bin', 'birthday-bash', '--target-dir', target], {
    cwd: checkout,
    env,
  });
  return join(target, 'debug', 'birthday-bash');
}

function check(binary, capture) {
  run(
    process.execPath,
    [
      'node_modules/@playwright/test/cli.js',
      'test',
      '--project=chromium',
      '--workers=1',
      'stick-figure-dance.spec.ts',
    ],
    {
      cwd: web,
      env: {
        ...process.env,
        BIRTHDAY_BASH_POSE_MODEL: model,
        BIRTHDAY_BASH_REQUIRE_POSE_MODEL: '1',
        BIRTHDAY_BASH_STAGE_BINARY: binary,
        BIRTHDAY_BASH_STAGE_CAPTURE: capture ?? '',
      },
    },
  );
}

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function record(binary, destination, name) {
  const frames = join(destination, `${name}-frames`);
  check(binary, frames);
  const { framesPerSecond } = JSON.parse(
    readFileSync(join(frames, 'frames.json'), 'utf8'),
  );
  run('ffmpeg', [
    '-loglevel',
    'error',
    '-framerate',
    String(framesPerSecond),
    '-i',
    join(frames, '%d.png'),
    '-vf',
    'scale=360:600',
    '-c:v',
    'libx264',
    '-pix_fmt',
    'yuv420p',
    '-movflags',
    '+faststart',
    join(destination, `${name}.mp4`),
  ]);
  rmSync(frames, { recursive: true });
}

function compare(revision) {
  const baseline = git(
    'rev-parse',
    '--verify',
    '--end-of-options',
    `${revision}^{commit}`,
  );
  const current = git('rev-parse', 'HEAD');
  const workingTreeChanges = git('status', '--porcelain').length > 0;
  run('ffmpeg', ['-version'], { stdio: 'ignore' });
  const output = join(root, 'target', 'stick-figure');
  mkdirSync(output, { recursive: true });
  const destination = mkdtempSync(join(output, 'comparison-'));
  const checkout = join(destination, 'baseline');
  const archive = join(checkout, 'source.tar');
  mkdirSync(checkout);
  console.log(`Comparison output: ${destination}`);
  try {
    run('git', ['archive', '--output', archive, baseline], { cwd: root });
    run('tar', ['-xf', archive, '-C', checkout]);
    const baselineWeb = join(checkout, 'web');
    const lockfile = 'package-lock.json';
    if (
      readFileSync(join(baselineWeb, lockfile)).equals(
        readFileSync(join(web, lockfile)),
      )
    ) {
      symlinkSync(
        join(web, 'node_modules'),
        join(baselineWeb, 'node_modules'),
        'dir',
      );
    } else {
      run('npm', ['ci', '--no-audit', '--no-fund'], { cwd: baselineWeb });
    }
    const before = build(checkout);
    const after = build(root);
    writeFileSync(
      join(destination, 'builds.json'),
      `${JSON.stringify(
        {
          before: {
            revision: baseline,
            executable: before,
            sha256: sha256(before),
          },
          after: {
            revision: current,
            workingTreeChanges,
            executable: after,
            sha256: sha256(after),
          },
          poseModel: { path: model, sha256: sha256(model) },
        },
        null,
        2,
      )}\n`,
    );
    record(before, destination, 'before');
    record(after, destination, 'after');
    console.log(
      `Saved before.mp4, after.mp4, and builds.json in ${destination}`,
    );
  } finally {
    rmSync(checkout, { recursive: true });
  }
}

try {
  const args = process.argv.slice(2);
  if (args.length && (args.length !== 2 || args[0] !== '--compare')) {
    throw new Error(
      'Usage: npm --prefix web run test:stick-figure [-- --compare REVISION]',
    );
  }
  try {
    if (!statSync(model).isFile()) throw new Error('Expected a regular file.');
    accessSync(model, constants.R_OK);
  } catch (error) {
    throw new Error(
      `Cannot read the trained pose model at ${model}. See scripts/pose/README.md.`,
      { cause: error },
    );
  }
  if (args.length) compare(args[1]);
  else check(build(root));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
