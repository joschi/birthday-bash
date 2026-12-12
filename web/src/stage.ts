import * as THREE from 'three';
import type { RoomState, ServerEvent } from './types';

function wsUrl(): string {
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${proto}//${window.location.host}/ws`;
}

export function mountStage(root: HTMLElement): () => void {
  root.innerHTML = `
    <div class="stage-root">
      <canvas class="stage-canvas" data-testid="stage-canvas"></canvas>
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

  const canvas = root.querySelector<HTMLCanvasElement>('[data-testid="stage-canvas"]')!;
  const wsStatusEl = root.querySelector<HTMLElement>('[data-testid="ws-status"]')!;
  const stageCountEl = root.querySelector<HTMLElement>('[data-testid="stage-count"]')!;
  const qrBoxEl = root.querySelector<HTMLElement>('[data-testid="stage-qr"]')!;
  const qrUrlEl = root.querySelector<HTMLElement>('[data-testid="stage-qr-url"]')!;
  const unlockOverlay = root.querySelector<HTMLElement>('[data-testid="audio-unlock-overlay"]')!;

  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x181c30, 1);

  const scene = new THREE.Scene();
  const aspect = Math.max(root.clientWidth, 1) / Math.max(root.clientHeight, 1);
  const frustumHeight = 10;
  const camera = new THREE.OrthographicCamera(
    (-frustumHeight * aspect) / 2,
    (frustumHeight * aspect) / 2,
    frustumHeight / 2,
    -frustumHeight / 2,
    0.1,
    100,
  );
  camera.position.set(0, 0, 10);

  // Subtle stage floor band so WebGL2 output is immediately visible.
  const floorGeo = new THREE.PlaneGeometry(40, 3.2);
  const floorMat = new THREE.MeshBasicMaterial({ color: 0x252b48 });
  const floor = new THREE.Mesh(floorGeo, floorMat);
  floor.position.set(0, -3.4, -1);
  scene.add(floor);

  const resize = () => {
    const w = Math.max(root.clientWidth, 1);
    const h = Math.max(root.clientHeight, 1);
    const nextAspect = w / h;
    camera.left = (-frustumHeight * nextAspect) / 2;
    camera.right = (frustumHeight * nextAspect) / 2;
    camera.top = frustumHeight / 2;
    camera.bottom = -frustumHeight / 2;
    camera.updateProjectionMatrix();
    renderer.setSize(w, h, false);
  };
  resize();
  window.addEventListener('resize', resize);

  let rafId = 0;
  const animate = () => {
    rafId = window.requestAnimationFrame(animate);
    renderer.render(scene, camera);
  };
  animate();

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

  const applyRoomState = (room: RoomState) => {
    stageCountEl.textContent = `${room.active_stage_count}/10 on Stage`;
    qrUrlEl.textContent = room.join_url;
    qrBoxEl.hidden = !room.show_qr;
  };

  let socket: WebSocket | null = null;
  let reconnectTimer: number | null = null;
  let disposed = false;

  const connect = () => {
    if (disposed) return;
    socket = new WebSocket(wsUrl());
    socket.addEventListener('open', () => {
      wsStatusEl.textContent = 'Live';
    });
    socket.addEventListener('message', (event) => {
      try {
        const msg = JSON.parse(String(event.data)) as ServerEvent;
        if (msg.type === 'room_state') {
          applyRoomState(msg.room);
        }
      } catch {
        // Ignore malformed server frames.
      }
    });
    socket.addEventListener('close', () => {
      if (disposed) return;
      wsStatusEl.textContent = 'Reconnecting…';
      reconnectTimer = window.setTimeout(connect, 1500);
    });
  };
  connect();

  return () => {
    disposed = true;
    window.cancelAnimationFrame(rafId);
    window.removeEventListener('resize', resize);
    if (reconnectTimer !== null) {
      window.clearTimeout(reconnectTimer);
    }
    socket?.close();
    floorGeo.dispose();
    floorMat.dispose();
    renderer.dispose();
    void audioCtx?.close();
  };
}
