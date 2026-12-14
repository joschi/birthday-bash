import { connectRoomSocket } from './roomSocket';
import { createStageRenderer } from './stageRenderer';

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
      <canvas class="stage-canvas" data-testid="stage-canvas"></canvas>
      <div class="stage-spotlight" data-testid="stage-spotlight" hidden></div>
      <div class="stage-hud" data-testid="stage-hud">
        <span data-testid="ws-status">Connecting…</span>
        <span>•</span>
        <span data-testid="stage-count">0/10 on Stage</span>
      </div>
      <div class="stage-qr" data-testid="stage-qr" hidden>
        <img src="/api/qr.svg" alt="QR code to join Birthday Bash" />
        <div class="stage-qr-url" data-testid="stage-qr-url"></div>
      </div>
      <div class="stage-unlock-overlay" data-testid="audio-unlock-overlay" role="button" tabindex="0">
        <h1>Birthday Bash Stage</h1>
        <p>Click anywhere to start Stage &amp; Audio before casting to TV.</p>
        <button class="stage-unlock-btn" type="button">Start Stage &amp; Audio</button>
      </div>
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
  const stageRenderer = createStageRenderer(root, canvas, spotlight);

  let audioCtx: AudioContext | null = null;
  const unlockAudio = () => {
    if (!audioCtx && typeof window.AudioContext !== 'undefined') {
      audioCtx = new window.AudioContext();
    }
    if (audioCtx && audioCtx.state === 'suspended') {
      void audioCtx.resume();
    }
    unlockOverlay.hidden = true;
  };
  unlockOverlay.addEventListener('click', unlockAudio);
  unlockOverlay.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      unlockAudio();
    }
  });

  const disconnectSocket = connectRoomSocket(
    (status) => {
      wsStatusEl.textContent = status;
    },
    (room) => {
      stageRenderer.setCharacters(
        room.characters,
        room.show_nameplates,
        room.track_playing,
        room.spotlight_character_id,
      );
      stageCountEl.textContent = `${room.active_stage_count}/10 on Stage`;
      qrUrlEl.textContent = room.join_url;
      qrBoxEl.hidden = !room.show_qr;
    },
  );

  return () => {
    disconnectSocket();
    stageRenderer.dispose();
    void audioCtx?.close();
  };
}
