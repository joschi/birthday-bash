import { showModes } from './performanceTrack';
import { connectRoomSocket } from './roomSocket';
import { createStageAudio } from './stageAudio';
import { createStageRenderer } from './stageRenderer';
import { STAGE_CAPACITY } from './types';

function requireElement<T extends Element>(
  root: ParentNode,
  selector: string,
): T {
  const el = root.querySelector<T>(selector);
  if (!el) {
    throw new Error(`Missing required element: ${selector}`);
  }
  return el;
}

export function mountStage(root: HTMLElement): () => void {
  root.innerHTML = `
    <div class="stage-root">
      <img class="stage-backdrop" data-testid="stage-backdrop" alt="">
      <div class="stage-lights" hidden></div>
      <canvas class="stage-canvas" data-testid="stage-canvas"></canvas>
      <div class="stage-spotlight" data-testid="stage-spotlight" hidden></div>
      <div class="stage-curtains" data-testid="theater-curtains" hidden></div>
      <div class="stage-birthday" hidden>
        <h1></h1>
        <p hidden></p>
        <img src="/assets/props/cake.svg" alt="Birthday cake with candles">
      </div>
      <div class="stage-confetti" data-testid="birthday-confetti" aria-hidden="true" hidden>
        ${Array.from(
          { length: 28 },
          (_, index) =>
            `<i style="--x:${(index * 37) % 100}%;--delay:-${index * 0.23}s;--hue:${index * 47};--drift:${index % 2 ? 80 : -80}px"></i>`,
        ).join('')}
      </div>
      <p class="stage-caption" hidden></p>
      <p class="stage-audio-error" role="status" hidden></p>
      <div class="stage-hud" data-testid="stage-hud">
        <span data-testid="ws-status">Connecting…</span>
        <span>•</span>
        <span data-testid="stage-count">0/${STAGE_CAPACITY} on Stage</span>
      </div>
      <div class="stage-qr" data-testid="stage-qr" hidden>
        <img src="/api/qr.svg" alt="QR code to join Birthday Bash" />
        <div class="stage-qr-url" data-testid="stage-qr-url"></div>
      </div>
      <div class="stage-unlock-overlay" data-testid="audio-unlock-overlay" role="button" tabindex="0">
        <h1>Birthday Bash Stage</h1>
        <p>Start audio before casting this tab to the TV.</p>
        <p class="stage-unlock-error" role="status" hidden></p>
        <button class="stage-unlock-btn" type="button">Start Stage &amp; Audio</button>
      </div>
      <a class="source-link stage-source-link" href="/source">Source and license</a>
    </div>
  `;

  const canvas = requireElement<HTMLCanvasElement>(
    root,
    '[data-testid="stage-canvas"]',
  );
  const wsStatusEl = requireElement<HTMLElement>(
    root,
    '[data-testid="ws-status"]',
  );
  const stageCountEl = requireElement<HTMLElement>(
    root,
    '[data-testid="stage-count"]',
  );
  const qrBoxEl = requireElement<HTMLElement>(root, '[data-testid="stage-qr"]');
  const qrUrlEl = requireElement<HTMLElement>(
    root,
    '[data-testid="stage-qr-url"]',
  );
  const unlockOverlay = requireElement<HTMLElement>(
    root,
    '[data-testid="audio-unlock-overlay"]',
  );

  const spotlight = requireElement<HTMLElement>(
    root,
    '[data-testid="stage-spotlight"]',
  );
  const backdrop = requireElement<HTMLImageElement>(root, '.stage-backdrop');
  const lights = requireElement<HTMLElement>(root, '.stage-lights');
  const birthday = requireElement<HTMLElement>(root, '.stage-birthday');
  const birthdayTitle = requireElement<HTMLElement>(birthday, 'h1');
  const birthdayAge = requireElement<HTMLElement>(birthday, 'p');
  const confetti = requireElement<HTMLElement>(root, '.stage-confetti');
  const curtains = requireElement<HTMLElement>(root, '.stage-curtains');
  const caption = requireElement<HTMLElement>(root, '.stage-caption');
  const audioError = requireElement<HTMLElement>(root, '.stage-audio-error');
  const unlockError = requireElement<HTMLElement>(root, '.stage-unlock-error');
  const audio = createStageAudio((message) => {
    audioError.textContent = message;
    audioError.hidden = !message;
  });
  const stageRenderer = createStageRenderer(root, canvas, spotlight, () => {
    const frame = audio.frame();
    const text = frame?.cue?.caption ?? '';
    if (caption.textContent !== text) {
      caption.textContent = text;
      caption.hidden = !text;
    }
    const dancing = frame?.track.mode === 'dance_party';
    lights.hidden = !dancing;
    if (dancing) {
      const pulse = (1 + Math.cos(frame.beat * Math.PI * 2)) / 2;
      lights.style.opacity = String(
        0.23 + pulse * 0.32 + frame.amplitude * 0.3,
      );
      lights.style.setProperty(
        '--beam-hue',
        String(Math.floor(frame.beat / 4) * 55),
      );
    }
    confetti.hidden = frame?.track.mode !== 'birthday_bash';
    return frame;
  });

  async function unlockAudio() {
    try {
      await audio.unlock();
      unlockOverlay.hidden = true;
    } catch {
      unlockError.textContent = 'Could not start audio. Try again.';
      unlockError.hidden = false;
    }
  }
  unlockOverlay.addEventListener('click', () => void unlockAudio());
  unlockOverlay.addEventListener('keydown', (event) => {
    if (
      event.target === unlockOverlay &&
      (event.key === 'Enter' || event.key === ' ')
    ) {
      event.preventDefault();
      void unlockAudio();
    }
  });

  const disconnectSocket = connectRoomSocket(
    (status) => {
      wsStatusEl.textContent = status;
    },
    (room, initial) => {
      const url = showModes[room.backdrop].backdrop;
      if (backdrop.getAttribute('src') !== url) backdrop.src = url;
      birthday.hidden = room.show_mode !== 'birthday_bash';
      birthdayTitle.textContent = room.birthday_name
        ? `Happy Birthday, ${room.birthday_name}!`
        : 'Happy Birthday!';
      birthdayAge.hidden = room.birthday_age === null;
      birthdayAge.textContent =
        room.birthday_age === null ? '' : `Age ${room.birthday_age}`;
      curtains.hidden = room.show_mode !== 'rhyme_theater';
      audio.setRoom(room);
      stageRenderer.setRoom(room, initial);
      stageCountEl.textContent = `${room.active_stage_count}/${STAGE_CAPACITY} on Stage`;
      qrUrlEl.textContent = room.join_url;
      qrBoxEl.hidden = !room.show_qr;
    },
  );

  return () => {
    disconnectSocket();
    stageRenderer.dispose();
    audio.dispose();
  };
}
