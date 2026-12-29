import * as THREE from 'three';
import { type BvhMotion, loadBvhMotion, type MotionName } from './bvhMotion';
import { type PerformanceFrame, performanceTracks } from './performanceTrack';
import { loadStageCharacter, type StageCharacter } from './stageCharacter';
import { createStageTravel } from './stageTravel';
import type { Character, RoomState } from './types';

interface CharacterVisual {
  character: Character;
  controller: AbortController;
  visual?: StageCharacter;
  failed?: boolean;
  lift: number;
}

export interface StageRendererHandle {
  setRoom: (room: RoomState, initial: boolean) => void;
  dispose: () => void;
}

export function createStageRenderer(
  root: HTMLElement,
  canvas: HTMLCanvasElement,
  spotlight: HTMLElement,
  performanceFrame: () => PerformanceFrame | null,
): StageRendererHandle {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: true,
  });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x181c30, 0);

  const scene = new THREE.Scene();
  const frustumHeight = 10;
  const camera = new THREE.OrthographicCamera(-5, 5, 5, -5, 0.1, 100);
  camera.position.set(0, 0, 10);

  const floorGeo = new THREE.PlaneGeometry(40, 3.2);
  const floorMat = new THREE.MeshBasicMaterial({
    color: 0x181c30,
    opacity: 0.22,
    transparent: true,
  });
  const floor = new THREE.Mesh(floorGeo, floorMat);
  floor.position.set(0, -3.4, -1);
  scene.add(floor);

  const entries = new Map<string, CharacterVisual>();
  const travel = createStageTravel();
  const motionController = new AbortController();
  const motion: Partial<Record<MotionName, BvhMotion>> = {};
  const requested = new Set<MotionName>();
  let showNameplates = true;
  let hostSpotlight: string | null = null;
  let spotlightId: string | null = null;
  let previousFrame: PerformanceFrame | null = null;
  let cueCharacter: Character | undefined;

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

  const positionCharacter = ({ character, visual, lift }: CharacterVisual) => {
    const placement = travel.placement(character.id);
    if (!visual || !placement) return;
    const { position, departing } = placement;
    const stageWidth = camera.right - camera.left;
    const paddedWidth = visual.aspect * 1.08 + 0.18;
    const height = Math.min(
      1.7,
      (stageWidth * position.cellWidth) / paddedWidth,
    );
    const x = camera.left + stageWidth * position.x;
    visual.group.position.set(x, position.y, position.depth);
    visual.group.scale.setScalar(height);
    const labelY = position.y + lift * height;
    visual.label.style.left = `${position.x * 100}%`;
    visual.label.style.top = `${((camera.top - labelY + 0.08) / frustumHeight) * 100}%`;
    if (!departing && character.id === spotlightId) {
      spotlight.style.left = visual.label.style.left;
      spotlight.style.top = `${((camera.top - labelY - height / 2) / frustumHeight) * 100}%`;
      spotlight.style.width = `${(height * paddedWidth * 1.25 * root.clientHeight) / frustumHeight}px`;
      spotlight.hidden = false;
    }
  };
  const removeCharacter = (entry: CharacterVisual) => {
    entry.controller.abort();
    entry.visual?.dispose();
    entries.delete(entry.character.id);
  };
  const removeAbsentVisuals = () => {
    for (const [id, entry] of entries) {
      if (!travel.placement(id)) removeCharacter(entry);
    }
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

  const updateSpotlight = (frame: PerformanceFrame | null) => {
    const turn = frame?.cue?.turn;
    const previousTurn =
      frame?.track === previousFrame?.track
        ? previousFrame?.cue?.turn
        : undefined;
    if (turn === undefined) {
      cueCharacter = undefined;
    } else if (
      turn !== previousTurn ||
      !cueCharacter ||
      travel.placement(cueCharacter.id)?.departing !== false
    ) {
      const occupied = [...entries.values()]
        .filter(({ character }) => {
          const placement = travel.placement(character.id);
          return placement?.ready && !placement.departing;
        })
        .map(({ character }) => character)
        .sort((a, b) => (a.slot ?? 0) - (b.slot ?? 0));
      const previous = cueCharacter && travel.placement(cueCharacter.id);
      const previousOnStage = previous && !previous.departing;
      const lastSlot =
        cueCharacter &&
        (previousOnStage
          ? entries.get(cueCharacter.id)?.character.slot
          : cueCharacter.slot);
      let index = turn;
      if (
        previousTurn !== undefined &&
        turn >= previousTurn &&
        lastSlot != null
      ) {
        const successor = occupied.findIndex(
          ({ slot }) =>
            slot !== null &&
            (previousOnStage ? slot > lastSlot : slot >= lastSlot),
        );
        index = Math.max(0, successor) + Math.max(0, turn - previousTurn - 1);
      }
      cueCharacter = occupied.length
        ? occupied[index % occupied.length]
        : undefined;
    }
    previousFrame = frame;
    const next = hostSpotlight ?? cueCharacter?.id ?? null;
    if (next === spotlightId) return;
    spotlightId = next;
    spotlight.hidden = true;
    const entry = next && entries.get(next);
    if (entry) positionCharacter(entry);
  };

  let rafId = 0;
  const animate = (now: number) => {
    rafId = window.requestAnimationFrame(animate);
    const performance = performanceFrame();
    updateSpotlight(performance);
    travel.advance(now);
    for (const [id, entry] of entries) {
      const placement = travel.placement(id);
      if (!placement) {
        removeCharacter(entry);
        continue;
      }
      if (!entry.visual) continue;
      const lift = entry.visual.animate(
        now,
        entry.character.slot ?? 0,
        motion,
        performance,
        placement.travel,
      );
      if (placement.travel || lift !== entry.lift) {
        entry.lift = lift;
        positionCharacter(entry);
      }
    }
    renderer.render(scene, camera);
  };
  rafId = window.requestAnimationFrame(animate);

  return {
    setRoom(room, initial) {
      const characters = travel.setRoster(
        room.characters,
        performance.now(),
        initial ? 'snapshot' : 'update',
      );
      removeAbsentVisuals();
      hostSpotlight = room.spotlight_character_id;
      showNameplates = room.show_nameplates;

      if (characters.some(({ rig_type }) => rig_type === 'humanoid')) {
        requestMotion('idle');
        requestMotion('wave');
        const performanceMotion = performanceTracks[room.track].motion;
        if (room.track_playing && performanceMotion)
          requestMotion(performanceMotion);
      }
      for (const { visual } of entries.values()) {
        if (visual) visual.label.hidden = !showNameplates;
      }
      for (const character of characters) {
        if (cueCharacter?.id === character.id) cueCharacter = character;
        const existing = entries.get(character.id);
        const unchanged =
          existing?.character.rig_url === character.rig_url &&
          existing.character.texture_url === character.texture_url;
        if (existing) {
          existing.character = character;
          if (initial) existing.lift = 0;
          if (existing.visual)
            existing.visual.label.textContent = character.name;
          positionCharacter(existing);
        }
        if (unchanged && existing && !existing.failed) continue;
        const controller = new AbortController();
        existing?.controller.abort();
        const entry = existing ?? {
          character,
          controller,
          lift: 0,
        };
        entry.controller = controller;
        entry.failed = false;
        entries.set(character.id, entry);
        void loadStageCharacter(character, controller.signal)
          .then((visual) => {
            if (controller.signal.aborted) {
              visual.dispose();
              return;
            }
            travel.reportRig(character.id, 'loaded', performance.now());
            removeAbsentVisuals();
            entry.visual?.dispose();
            entry.visual = visual;
            visual.label.textContent = entry.character.name;
            visual.label.hidden = !showNameplates;
            scene.add(visual.group);
            canvas.parentElement?.append(visual.label);
            positionCharacter(entry);
          })
          .catch((error) => {
            if (!controller.signal.aborted) {
              entry.failed = true;
              travel.reportRig(character.id, 'failed', performance.now());
              removeAbsentVisuals();
              if (travel.placement(character.id)?.departing === false)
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
