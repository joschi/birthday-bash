import type { MotionName } from './bvhMotion';
import type { ShowMode, Track } from './types';

interface PerformanceCue {
  beat: number;
  caption: string;
}

export interface PerformanceTrack {
  title: string;
  mode: ShowMode;
  audioUrl: string;
  bpm: number;
  motion?: MotionName;
  cues?: readonly PerformanceCue[];
}

const twinkleCues: readonly PerformanceCue[] = [
  { beat: 0, caption: 'Twinkle, twinkle, little star' },
  { beat: 8, caption: 'How I wonder what you are' },
  { beat: 16, caption: 'Up above the world so high' },
  { beat: 24, caption: 'Like a diamond in the sky' },
  { beat: 32, caption: 'Twinkle, twinkle, little star' },
  { beat: 40, caption: 'How I wonder what you are' },
];

export const showModes: Record<ShowMode, { title: string; backdrop: string }> =
  {
    dance_party: {
      title: 'Dance Party',
      backdrop: '/assets/backdrops/dance.svg',
    },
    birthday_bash: {
      title: 'Birthday Bash',
      backdrop: '/assets/backdrops/birthday.svg',
    },
    rhyme_theater: {
      title: 'Rhyme Theater',
      backdrop: '/assets/backdrops/rhyme.svg',
    },
  };

export const performanceTracks: Record<Track, PerformanceTrack> = {
  dance: {
    title: 'Elevate',
    mode: 'dance_party',
    audioUrl: '/assets/music/dance.ogg',
    bpm: 87,
    motion: 'dance',
  },
  happy_birthday: {
    title: 'Happy Birthday',
    mode: 'birthday_bash',
    audioUrl: '/assets/music/happy-birthday.ogg',
    bpm: 94,
    motion: 'cheer',
  },
  twinkle: {
    title: 'Twinkle, Twinkle, Little Star',
    mode: 'rhyme_theater',
    audioUrl: '/assets/music/twinkle.ogg',
    bpm: 88,
    motion: 'wave',
    cues: twinkleCues,
  },
  twinkle_slow: {
    title: 'Twinkle, Twinkle, Little Star (slow)',
    mode: 'rhyme_theater',
    audioUrl: '/assets/music/twinkle-slow.ogg',
    bpm: 72,
    motion: 'wave',
    cues: twinkleCues,
  },
};

export interface PerformanceFrame {
  track: PerformanceTrack;
  beat: number;
  cue?: { caption: string; turn: number };
  amplitude: number;
}
