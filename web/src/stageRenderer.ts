import * as THREE from 'three';
import { type BvhMotion, loadBvhMotion, type MotionName } from './bvhMotion';
import { loadStageCharacter, type StageCharacter } from './stageCharacter';
import type { Character } from './types';

interface StageEntry {
  character: Character;
  controller: AbortController;
  visual?: StageCharacter;
  failed?: boolean;
}

export interface StageRendererHandle {
  setCharacters: (
    characters: Character[],
    showNameplates: boolean,
    trackPlaying?: boolean,
    spotlightId?: string | null,
  ) => void;
  dispose: () => void;
}

export function createStageRenderer(
  root: HTMLElement,
  canvas: HTMLCanvasElement,
  spotlight: HTMLElement,
): StageRendererHandle {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: false,
  });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x181c30, 1);

  const scene = new THREE.Scene();
  const frustumHeight = 10;
  const camera = new THREE.OrthographicCamera(-5, 5, 5, -5, 0.1, 100);
  camera.position.set(0, 0, 10);

  const floorGeo = new THREE.PlaneGeometry(40, 3.2);
  const floorMat = new THREE.MeshBasicMaterial({ color: 0x252b48 });
  const floor = new THREE.Mesh(floorGeo, floorMat);
  floor.position.set(0, -3.4, -1);
  scene.add(floor);

  const entries = new Map<string, StageEntry>();
  const motionController = new AbortController();
  const motion: Partial<Record<MotionName, BvhMotion>> = {};
  const requested = new Set<MotionName>();
  let trackPlaying = false;
  let showNameplates = true;
  let spotlightId: string | null = null;

  const requestMotion = (name: MotionName) => {
    if (requested.has(name)) return;
    requested.add(name);
    void loadBvhMotion(name, motionController.signal)
      .then((clip) => {
        motion[name] = clip;
      })
      .catch((error) => {
        requested.delete(name);
        if (!motionController.signal.aborted) console.warn(error);
      });
  };

  const positionCharacter = ({ character, visual }: StageEntry) => {
    if (!visual || character.slot === null) return;
    const slot = character.slot;
    const front = slot >= 5;
    const column = slot % 5;
    const y = front ? -3.85 : -1.65;
    const fraction = (column + (front ? 0.58 : 0.42)) / 5;
    const stageWidth = camera.right - camera.left;
    const paddedWidth = visual.aspect * 1.08 + 0.18;
    const height = Math.min(1.7, stageWidth / paddedWidth);
    const halfWidth = (height * paddedWidth) / 2;
    const x = THREE.MathUtils.clamp(
      camera.left + stageWidth * fraction,
      camera.left + halfWidth,
      camera.right - halfWidth,
    );
    visual.group.position.set(x, y, front ? 1 : 0);
    visual.group.scale.setScalar(height);
    visual.label.style.left = `${((x - camera.left) / stageWidth) * 100}%`;
    visual.label.style.top = `${((camera.top - y + 0.08) / frustumHeight) * 100}%`;
    visual.label.textContent = character.name;
    visual.label.hidden = !showNameplates;
    if (character.id === spotlightId) {
      spotlight.style.left = visual.label.style.left;
      spotlight.style.top = `${((camera.top - y - height / 2) / frustumHeight) * 100}%`;
      spotlight.style.width = `${(height * paddedWidth * 1.25 * root.clientHeight) / frustumHeight}px`;
      spotlight.hidden = false;
    }
  };
  const removeCharacter = (entry: StageEntry) => {
    entry.controller.abort();
    entry.visual?.dispose();
    entries.delete(entry.character.id);
  };

  const resize = () => {
    const w = Math.max(root.clientWidth, 1);
    const h = Math.max(root.clientHeight, 1);
    const aspect = w / h;
    camera.left = (-frustumHeight * aspect) / 2;
    camera.right = (frustumHeight * aspect) / 2;
    camera.top = frustumHeight / 2;
    camera.bottom = -frustumHeight / 2;
    camera.updateProjectionMatrix();
    renderer.setSize(w, h, false);
    entries.forEach(positionCharacter);
  };
  resize();
  window.addEventListener('resize', resize);

  let rafId = 0;
  const animate = (now: number) => {
    rafId = window.requestAnimationFrame(animate);
    for (const entry of entries.values()) {
      entry.visual?.animate(
        now,
        entry.character.slot ?? 0,
        motion,
        trackPlaying,
      );
    }
    renderer.render(scene, camera);
  };
  rafId = window.requestAnimationFrame(animate);

  return {
    setCharacters(characters, nameplates, playing = false, selectedId = null) {
      spotlightId = selectedId;
      spotlight.hidden = true;
      showNameplates = nameplates;
      trackPlaying = playing;
      if (characters.some(({ rig_type }) => rig_type === 'humanoid')) {
        requestMotion('idle');
        requestMotion('wave');
        if (trackPlaying) requestMotion('dance');
      }
      const active = new Set(characters.map(({ id }) => id));
      for (const entry of entries.values()) {
        if (!active.has(entry.character.id)) removeCharacter(entry);
      }

      for (const character of characters) {
        const existing = entries.get(character.id);
        if (
          existing &&
          !existing.failed &&
          existing.character.rig_url === character.rig_url &&
          existing.character.texture_url === character.texture_url
        ) {
          existing.character = character;
          positionCharacter(existing);
          continue;
        }
        const controller = new AbortController();
        existing?.controller.abort();
        const entry: StageEntry = {
          character,
          controller,
          visual: existing?.visual,
        };
        entries.set(character.id, entry);
        void loadStageCharacter(
          character,
          controller.signal,
          existing === undefined,
        )
          .then((visual) => {
            if (controller.signal.aborted) {
              visual.dispose();
              return;
            }
            entry.visual?.dispose();
            entry.visual = visual;
            scene.add(visual.group);
            canvas.parentElement?.append(visual.label);
            positionCharacter(entry);
          })
          .catch((error) => {
            if (!controller.signal.aborted) {
              if (entry.visual) {
                entry.failed = true;
              } else {
                removeCharacter(entry);
              }
              console.error('Could not show Character on Stage', error);
            }
          });
      }
    },
    dispose: () => {
      motionController.abort();
      window.cancelAnimationFrame(rafId);
      window.removeEventListener('resize', resize);
      entries.forEach(removeCharacter);
      floorGeo.dispose();
      floorMat.dispose();
      renderer.dispose();
    },
  };
}
