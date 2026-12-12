export interface RoomState {
  show_mode: string;
  show_qr: boolean;
  show_nameplates: boolean;
  join_url: string;
  pin_required: boolean;
  active_stage_count: number;
}

export type ServerEvent = {
  type: 'room_state';
  room: RoomState;
};
