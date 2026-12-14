import {
  type PerformanceFrame,
  type PerformanceTrack,
  performanceTracks,
} from './performanceTrack';
import type { RoomState } from './types';

interface Playback {
  track: PerformanceTrack;
  startedAt: number | null;
  elapsed: number;
  receivedAt: number;
}

export function createStageAudio(reportError: (message: string) => void) {
  const lifetime = new AbortController();
  const buffers = new Map<string, Promise<AudioBuffer>>();
  let context: AudioContext | undefined;
  let analyser: AnalyserNode | undefined;
  let samples: Float32Array<ArrayBuffer> | undefined;
  let playback: Playback | undefined;
  let pending: Playback | undefined;
  let active:
    | {
        source: AudioBufferSourceNode;
        contextTime: number;
        offset: number;
        duration: number;
        playback: Playback;
      }
    | undefined;

  function stop() {
    active?.source.stop();
    active?.source.disconnect();
    active = undefined;
  }

  function loadBuffer(ctx: AudioContext, url: string): Promise<AudioBuffer> {
    const cached = buffers.get(url);
    if (cached) return cached;
    const buffer = fetch(url, { signal: lifetime.signal })
      .then((response) => {
        if (!response.ok) throw new Error('Could not load the track.');
        return response.arrayBuffer();
      })
      .then((bytes) => ctx.decodeAudioData(bytes))
      .catch((error) => {
        buffers.delete(url);
        throw error;
      });
    buffers.set(url, buffer);
    return buffer;
  }

  async function start() {
    const current = playback;
    const ctx = context;
    const output = analyser;
    if (
      !current ||
      ctx?.state !== 'running' ||
      !output ||
      active ||
      pending === current ||
      lifetime.signal.aborted
    )
      return;
    pending = current;
    try {
      const buffer = await loadBuffer(ctx, current.track.audioUrl);
      if (playback !== current || lifetime.signal.aborted) return;
      const offset =
        current.elapsed + (performance.now() - current.receivedAt) / 1000;
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.loop = true;
      source.connect(output);
      const contextTime = ctx.currentTime;
      source.start(contextTime, offset % buffer.duration);
      active = {
        source,
        contextTime,
        offset,
        duration: buffer.duration,
        playback: current,
      };
      reportError('');
    } catch {
      if (playback === current && !lifetime.signal.aborted) {
        reportError('Could not play the track. Pause and play to try again.');
      }
    } finally {
      if (pending === current) pending = undefined;
    }
  }

  return {
    async unlock() {
      if (!context) {
        context = new AudioContext();
        analyser = context.createAnalyser();
        analyser.fftSize = 512;
        samples = new Float32Array(analyser.fftSize);
        analyser.connect(context.destination);
      }
      await context.resume();
      void start();
    },
    setRoom(room: RoomState) {
      const track = performanceTracks[room.track];
      if (!room.track_playing) {
        playback = undefined;
        stop();
        reportError('');
      } else if (
        playback?.track !== track ||
        playback.startedAt !== room.track_started_at_ms
      ) {
        stop();
        playback = {
          track,
          startedAt: room.track_started_at_ms,
          elapsed: room.track_elapsed_ms / 1000,
          receivedAt: performance.now(),
        };
        void start();
      }
    },
    frame(): PerformanceFrame | null {
      if (!active || !context || !analyser || !samples) return null;
      const { track } = active.playback;
      const elapsed = active.offset + context.currentTime - active.contextTime;
      analyser.getFloatTimeDomainData(samples);
      let energy = 0;
      for (const sample of samples) energy += sample * sample;
      const beat = ((elapsed % active.duration) * track.bpm) / 60;
      const cues = track.cues;
      let index = -1;
      if (cues) {
        while (index + 1 < cues.length && beat >= cues[index + 1].beat) index++;
      }
      const cue =
        cues && index >= 0
          ? {
              caption: cues[index].caption,
              turn: Math.floor(elapsed / active.duration) * cues.length + index,
            }
          : undefined;
      return {
        track,
        beat,
        cue,
        amplitude: Math.min(1, Math.sqrt(energy / samples.length) * 4),
      };
    },
    dispose() {
      lifetime.abort();
      stop();
      analyser?.disconnect();
      void context?.close();
    },
  };
}
