export const STAGE_CAPACITY = 10;

export type ShowMode = 'dance_party' | 'birthday_bash' | 'rhyme_theater';

export type Track = 'dance' | 'happy_birthday' | 'twinkle' | 'twinkle_slow';

export interface Character {
  id: string;
  name: string;
  rig_type: 'wobble' | 'humanoid' | 'four_leg' | 'winged';
  slot: number | null;
  texture_url: string;
  rig_url: string;
}

export interface RoomState {
  show_mode: ShowMode;
  show_qr: boolean;
  track: Track;
  backdrop: ShowMode;
  birthday_name: string;
  birthday_age: number | null;
  track_playing: boolean;
  track_started_at_ms: number | null;
  track_elapsed_ms: number;
  show_nameplates: boolean;
  spotlight_character_id: string | null;
  join_url: string;
  pin_required: boolean;
  active_stage_count: number;
  characters: Character[];
}

export type ServerEvent = {
  type: 'room_state';
  room: RoomState;
};
