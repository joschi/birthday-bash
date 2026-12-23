import type { RoomState, ServerEvent } from './types';

function wsUrl(): string {
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${proto}//${window.location.host}/ws`;
}

export function connectRoomSocket(
  onStatus: (status: string) => void,
  onRoomState: (room: RoomState, initial: boolean) => void,
): () => void {
  let socket: WebSocket | null = null;
  let reconnectTimer: number | null = null;
  let disposed = false;

  const connect = () => {
    if (disposed) return;
    socket = new WebSocket(wsUrl());
    let initial = true;
    socket.addEventListener('open', () => onStatus('Live'));
    socket.addEventListener('message', (event) => {
      try {
        const msg = JSON.parse(String(event.data)) as ServerEvent;
        if (msg.type === 'room_state') {
          const firstFrame = initial;
          initial = false;
          onRoomState(msg.room, firstFrame);
        }
      } catch {
        // Ignore malformed server frames.
      }
    });
    socket.addEventListener('close', () => {
      if (disposed) return;
      onStatus('Reconnecting…');
      reconnectTimer = window.setTimeout(connect, 1500);
    });
  };
  connect();

  return () => {
    disposed = true;
    if (reconnectTimer !== null) {
      window.clearTimeout(reconnectTimer);
    }
    socket?.close();
  };
}
