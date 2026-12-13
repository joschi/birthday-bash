import * as THREE from 'three';
import { loadStageCharacter, type StageCharacter } from './stageCharacter';
import type { Character } from './types';

interface StageSlot {
  character: Character;
  controller: AbortController;
  visual?: StageCharacter;
}

export interface StageRendererHandle {
  setCharacters: (characters: Character[], showNameplates: boolean) => void;
  dispose: () => void;
}

export function createStageRenderer(
  root: HTMLElement,
  canvas: HTMLCanvasElement,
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

  const slots = new Map<string, StageSlot>();
  let showNameplates = true;
  const positionCharacter = ({ character, visual }: StageSlot) => {
    if (!visual || character.slot === null) return;
    const slot = character.slot;
    const front = slot >= 5;
    const column = slot % 5;
    const y = front ? -3.85 : -1.65;
    const fraction = (column + (front ? 0.58 : 0.42)) / 5;
    visual.group.position.set(
      camera.left * (1 - 2 * fraction),
      y,
      front ? 1 : 0,
    );
    visual.group.scale.setScalar(1.7);
    visual.label.style.left = `${fraction * 100}%`;
    visual.label.style.top = `${((camera.top - y + 0.08) / frustumHeight) * 100}%`;
    visual.label.textContent = character.name;
    visual.label.hidden = !showNameplates;
  };
  const removeCharacter = (slot: StageSlot) => {
    slot.controller.abort();
    slot.visual?.dispose();
    slots.delete(slot.character.id);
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
    slots.forEach(positionCharacter);
  };
  resize();
  window.addEventListener('resize', resize);

  let rafId = 0;
  const animate = (now: number) => {
    rafId = window.requestAnimationFrame(animate);
    for (const slot of slots.values()) {
      slot.visual?.animate(now, slot.character.slot ?? 0);
    }
    renderer.render(scene, camera);
  };
  rafId = window.requestAnimationFrame(animate);

  return {
    setCharacters(characters, nameplates) {
      showNameplates = nameplates;
      const active = new Set(characters.map(({ id }) => id));
      for (const slot of slots.values()) {
        if (!active.has(slot.character.id)) removeCharacter(slot);
      }

      for (const character of characters) {
        const existing = slots.get(character.id);
        if (existing) {
          existing.character = character;
          positionCharacter(existing);
          continue;
        }
        const controller = new AbortController();
        const slot: StageSlot = { character, controller };
        slots.set(character.id, slot);
        void loadStageCharacter(character, controller.signal)
          .then((visual) => {
            if (controller.signal.aborted) {
              visual.dispose();
              return;
            }
            slot.visual = visual;
            scene.add(visual.group);
            canvas.parentElement?.append(visual.label);
            positionCharacter(slot);
          })
          .catch((error) => {
            if (!controller.signal.aborted) {
              slots.delete(character.id);
              console.error('Could not show Character on Stage', error);
            }
          });
      }
    },
    dispose: () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener('resize', resize);
      slots.forEach(removeCharacter);
      floorGeo.dispose();
      floorMat.dispose();
      renderer.dispose();
    },
  };
}
