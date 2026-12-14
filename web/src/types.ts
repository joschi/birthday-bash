export const STAGE_CAPACITY = 10;

export type ShowMode = 'dance_party' | 'birthday_bash' | 'rhyme_theater';

export interface Character {
  id: string;
  name: string;
  rig_type: 'wobble' | 'humanoid';
  slot: number | null;
  texture_url: string;
  rig_url: string;
}

export interface RoomState {
  show_mode: ShowMode;
  show_qr: boolean;
  track_playing?: boolean;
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
