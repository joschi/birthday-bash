import * as THREE from 'three';
import { type BvhMotion, loadBvhMotion, type MotionName } from './bvhMotion';
import { type PerformanceFrame, performanceTracks } from './performanceTrack';
import { loadStageCharacter, type StageCharacter } from './stageCharacter';
import {
  offStage,
  type StageMove,
  type StagePosition,
  sampleMove,
  stagePosition,
  startMove,
} from './stageLayout';
import type { Character, RoomState } from './types';

interface StageEntry {
  character: Character;
  controller: AbortController;
  visual?: StageCharacter;
  failed?: boolean;
  position: StagePosition;
  move?: StageMove;
  lift: number;
  departing: boolean;
  waitingFor?: string;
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

  const entries = new Map<string, StageEntry>();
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

  const positionCharacter = ({
    character,
    visual,
    position,
    lift,
    departing,
  }: StageEntry) => {
    if (!visual) return;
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
  const placeCharacter = (
    entry: StageEntry,
    target: StagePosition,
    now: number,
    initial: boolean,
  ) => {
    if (initial) {
      entry.position = target;
      entry.move = undefined;
      entry.lift = 0;
    } else {
      const current = entry.move?.to ?? entry.position;
      if (
        target.x === current.x &&
        target.y === current.y &&
        target.depth === current.depth &&
        target.cellWidth === current.cellWidth
      )
        return;
      const strength = entry.move
        ? sampleMove(entry.move, now).travel.strength
        : 0;
      entry.move = startMove(entry.position, target, now, strength);
      if (!entry.move) entry.position = target;
    }
  };
  const removeCharacter = (entry: StageEntry) => {
    entry.controller.abort();
    entry.visual?.dispose();
    entries.delete(entry.character.id);
  };
  const startExit = (entry: StageEntry, now: number) => {
    entry.waitingFor = undefined;
    placeCharacter(entry, offStage(entry.position), now, false);
    if (!entry.move) removeCharacter(entry);
  };
  const releaseExits = (incomingId: string, now: number) => {
    for (const entry of entries.values()) {
      if (entry.waitingFor === incomingId) startExit(entry, now);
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
      entries.get(cueCharacter.id)?.departing !== false
    ) {
      const occupied = [...entries.values()]
        .filter(({ visual, departing }) => visual && !departing)
        .map(({ character }) => character)
        .sort((a, b) => (a.slot ?? 0) - (b.slot ?? 0));
      const previous = cueCharacter && entries.get(cueCharacter.id);
      const previousOnStage = previous && !previous.departing;
      const lastSlot = previousOnStage
        ? previous.character.slot
        : cueCharacter?.slot;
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
    for (const entry of entries.values()) {
      if (!entry.visual) continue;
      const sample = entry.move && sampleMove(entry.move, now);
      if (sample?.finished && entry.departing) {
        removeCharacter(entry);
        continue;
      }
      const lift = entry.visual.animate(
        now,
        entry.character.slot ?? 0,
        motion,
        performance,
        sample?.travel,
      );
      if (sample) {
        entry.position = sample.position;
        if (sample.finished) entry.move = undefined;
      }
      if (sample || lift !== entry.lift) {
        entry.lift = lift;
        positionCharacter(entry);
      }
    }
    renderer.render(scene, camera);
  };
  rafId = window.requestAnimationFrame(animate);

  return {
    setRoom(room, initial) {
      const characters = room.characters
        .filter(({ slot }) => slot !== null)
        .sort((a, b) => (a.slot ?? 0) - (b.slot ?? 0));
      const now = performance.now();
      hostSpotlight = room.spotlight_character_id;
      showNameplates = room.show_nameplates;

      if (characters.some(({ rig_type }) => rig_type === 'humanoid')) {
        requestMotion('idle');
        requestMotion('wave');
        const performanceMotion = performanceTracks[room.track].motion;
        if (room.track_playing && performanceMotion)
          requestMotion(performanceMotion);
      }
      const active = new Set(characters.map(({ id }) => id));
      const previousCount = [...entries.values()].filter(
        ({ departing }) => !departing,
      ).length;
      const incomingByPosition = new Map(
        characters
          .filter(({ id }) => !entries.get(id)?.visual)
          .map(({ id, slot }) => [slot, id]),
      );
      for (const entry of entries.values()) {
        if (entry.visual) entry.visual.label.hidden = !showNameplates;
        if (active.has(entry.character.id)) continue;
        if (initial || !entry.visual) {
          removeCharacter(entry);
        } else if (entry.waitingFor && !active.has(entry.waitingFor)) {
          startExit(entry, now);
        } else if (!entry.departing) {
          entry.departing = true;
          const replacement = incomingByPosition.get(entry.character.slot);
          if (previousCount === characters.length && replacement) {
            entry.move = undefined;
            entry.waitingFor = replacement;
          } else {
            startExit(entry, now);
          }
        }
      }

      for (const [index, character] of characters.entries()) {
        if (cueCharacter?.id === character.id) cueCharacter = character;
        const target = stagePosition(index, characters.length);
        const existing = entries.get(character.id);
        const unchanged =
          existing?.character.rig_url === character.rig_url &&
          existing.character.texture_url === character.texture_url;
        if (existing) {
          existing.character = character;
          existing.departing = false;
          existing.waitingFor = undefined;
          placeCharacter(existing, target, now, initial);
          if (existing.visual)
            existing.visual.label.textContent = character.name;
          positionCharacter(existing);
        }
        if (unchanged && existing && !existing.failed) continue;
        const controller = new AbortController();
        existing?.controller.abort();
        const entry: StageEntry = existing ?? {
          character,
          controller,
          position: initial ? target : offStage(target),
          lift: 0,
          departing: false,
        };
        entry.controller = controller;
        entry.failed = false;
        if (!existing) placeCharacter(entry, target, now, initial);
        entries.set(character.id, entry);
        void loadStageCharacter(character, controller.signal)
          .then((visual) => {
            if (controller.signal.aborted) {
              visual.dispose();
              return;
            }
            const loadedAt = performance.now();
            if (!entry.visual && entry.move) {
              const target = entry.move.to;
              entry.position = offStage(target);
              entry.move = startMove(entry.position, target, loadedAt, 0);
            }
            entry.visual?.dispose();
            entry.visual = visual;
            visual.label.textContent = entry.character.name;
            visual.label.hidden = !showNameplates;
            scene.add(visual.group);
            canvas.parentElement?.append(visual.label);
            positionCharacter(entry);
            releaseExits(character.id, loadedAt);
          })
          .catch((error) => {
            if (!controller.signal.aborted) {
              entry.failed = true;
              releaseExits(character.id, performance.now());
              if (!entry.departing)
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
