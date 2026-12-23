import { performanceTracks, showModes } from './performanceTrack';
import { connectRoomSocket } from './roomSocket';
import {
  type Character,
  type RoomState,
  type ShowMode,
  STAGE_CAPACITY,
  type Track,
} from './types';

type HostAction =
  | { action: 'bring_on_stage'; id: string; replace_id?: string }
  | { action: 'send_backstage' | 'delete'; id: string }
  | { action: 'spotlight'; id: string | null }
  | { action: 'clear_stage' }
  | { action: 'show_mode'; show_mode: ShowMode }
  | { action: 'track'; track: Track }
  | { action: 'backdrop'; backdrop: ShowMode }
  | { action: 'playback'; playing: boolean }
  | { action: 'birthday'; name: string; age: number | null }
  | { action: 'overlays'; show_qr: boolean }
  | { action: 'overlays'; show_nameplates: boolean };

const tokenKey = 'birthday-bash-host-token';

function button(text: string, handler: () => void): HTMLButtonElement {
  const element = document.createElement('button');
  element.type = 'button';
  element.textContent = text;
  element.addEventListener('click', handler);
  return element;
}

export function mountHost(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="panel-shell host-shell">
      <h1>Host Console</h1>
      <p class="host-status" role="status">Connecting…</p>
      <button type="button" class="host-retry" hidden>Retry deletion</button>
      <form class="card host-login" hidden>
        <label for="host-pin">Host PIN</label>
        <input id="host-pin" name="pin" type="password" inputmode="numeric"
          maxlength="4" pattern="[0-9]{4}" required>
        <button type="submit">Unlock</button>
      </form>
      <fieldset class="host-controls" hidden>
        <legend class="host-sr-only">Stage controls</legend>
        <div class="card host-tools">
          <label>Show Mode <select class="host-mode"></select></label>
          <label>Track <select class="host-track"></select></label>
          <label>Backdrop <select class="host-backdrop"></select></label>
          <button type="button" class="host-play">Play</button>
        </div>
        <form class="card host-tools host-birthday" hidden>
          <label>Birthday Name <input class="host-birthday-name" maxlength="80"></label>
          <label>Birthday age <input class="host-birthday-age" type="number" min="0" max="255"></label>
          <button type="submit">Save birthday</button>
        </form>
        <div class="card host-tools">
          <button type="button" class="host-clear">Clear Stage</button>
          <label><input type="checkbox" class="host-nameplates"> Show nameplates</label>
          <label><input type="checkbox" class="host-qr"> Show join QR code</label>
        </div>
        <div class="host-roster">
          <section class="card" aria-labelledby="host-stage">
            <h2 id="host-stage">Stage</h2>
            <p class="host-count"></p>
            <ul class="host-stage-list"></ul>
          </section>
          <section class="card" aria-labelledby="host-backstage">
            <h2 id="host-backstage">Backstage</h2>
            <p class="host-count"></p>
            <ul class="host-backstage-list"></ul>
          </section>
        </div>
      </fieldset>
      <footer><a class="source-link" href="/source">Source and license</a></footer>
    </main>
  `;

  function element<T extends HTMLElement>(selector: string): T {
    const found = root.querySelector<T>(selector);
    if (!found) throw new Error(`Missing Host Console element ${selector}`);
    return found;
  }

  const login = element<HTMLFormElement>('.host-login');
  const pin = element<HTMLInputElement>('#host-pin');
  const unlock = element<HTMLButtonElement>('.host-login button');
  const status = element('.host-status');
  const retry = element<HTMLButtonElement>('.host-retry');
  const controls = element<HTMLFieldSetElement>('.host-controls');
  const mode = element<HTMLSelectElement>('.host-mode');
  const track = element<HTMLSelectElement>('.host-track');
  const backdrop = element<HTMLSelectElement>('.host-backdrop');
  const play = element<HTMLButtonElement>('.host-play');
  const birthday = element<HTMLFormElement>('.host-birthday');
  const birthdayName = element<HTMLInputElement>('.host-birthday-name');
  const birthdayAge = element<HTMLInputElement>('.host-birthday-age');
  for (const [id, { title }] of Object.entries(showModes)) {
    mode.add(new Option(title, id));
    backdrop.add(new Option(title, id));
  }
  let showMode: ShowMode | undefined;
  let trackPlaying = false;
  let editingBirthday = false;
  const clear = element<HTMLButtonElement>('.host-clear');
  const nameplates = element<HTMLInputElement>('.host-nameplates');
  const qr = element<HTMLInputElement>('.host-qr');
  const stageList = element<HTMLUListElement>('.host-stage-list');
  const backstageList = element<HTMLUListElement>('.host-backstage-list');
  const stageCount = element('#host-stage + p');
  const backstageCount = element('#host-backstage + p');
  const lifetime = new AbortController();
  let token = sessionStorage.getItem(tokenKey);
  let refreshId = 0;
  let rosterKey = '';
  let retryDelete: HostAction | null = null;

  function request(path: string, body?: Login | HostAction): Promise<Response> {
    const headers = new Headers();
    if (token) headers.set('Authorization', `Bearer ${token}`);
    if (body) headers.set('Content-Type', 'application/json');
    return fetch(path, {
      method: body ? 'POST' : 'GET',
      headers,
      body: body && JSON.stringify(body),
      signal: lifetime.signal,
      cache: 'no-store',
    });
  }

  function showLogin() {
    token = null;
    sessionStorage.removeItem(tokenKey);
    controls.hidden = true;
    if (login.hidden) {
      status.textContent = '';
      retry.hidden = true;
      login.hidden = false;
      pin.focus();
    }
  }

  async function refresh() {
    const id = ++refreshId;
    try {
      const response = await request('/api/host');
      if (id !== refreshId) return;
      if (response.status === 401) {
        showLogin();
        return;
      }
      if (!response.ok) throw new Error(await response.text());
      const room: RoomState = await response.json();
      if (id !== refreshId || lifetime.signal.aborted) return;
      if (controls.hidden) status.textContent = '';
      login.hidden = true;
      controls.hidden = false;
      renderShow(room);
      renderRoster(room);
    } catch (error) {
      if (id === refreshId) reportError(error);
    }
  }

  function reportError(error: unknown) {
    if (!lifetime.signal.aborted) {
      status.textContent =
        error instanceof Error ? error.message : 'Try again.';
    }
  }

  async function mutate(action: HostAction) {
    controls.disabled = true;
    retry.hidden = true;
    retryDelete = null;
    status.textContent = '';
    try {
      const response = await request('/api/host', action);
      if (response.status === 401) {
        showLogin();
        return;
      }
      if (!response.ok) throw new Error(await response.text());
      if (action.action === 'birthday') editingBirthday = false;
    } catch (error) {
      reportError(error);
      if (action.action === 'delete' && !lifetime.signal.aborted) {
        retryDelete = action;
        retry.hidden = false;
      }
    } finally {
      if (!controls.hidden) await refresh();
      controls.disabled = false;
    }
  }

  function renderShow(room: RoomState) {
    if (showMode !== room.show_mode) {
      track.replaceChildren();
      for (const [id, option] of Object.entries(performanceTracks)) {
        if (option.mode === room.show_mode)
          track.add(new Option(option.title, id));
      }
      showMode = room.show_mode;
    }
    mode.value = room.show_mode;
    track.value = room.track;
    backdrop.value = room.backdrop;
    trackPlaying = room.track_playing;
    play.textContent = trackPlaying ? 'Pause' : 'Play';
    birthday.hidden = room.show_mode !== 'birthday_bash';
    if (!editingBirthday) {
      birthdayName.value = room.birthday_name;
      birthdayAge.value = room.birthday_age?.toString() ?? '';
    }
  }

  function renderRoster(room: RoomState) {
    qr.checked = room.show_qr;
    nameplates.checked = room.show_nameplates;
    const key = JSON.stringify([room.characters, room.spotlight_character_id]);
    if (key === rosterKey) return;
    rosterKey = key;

    const active = room.characters.filter(({ slot }) => slot !== null);
    const backstage = room.characters.filter(({ slot }) => slot === null);
    const names = new Map<string, string[]>();
    for (const { id, name } of active) {
      const matches = names.get(name);
      if (matches) matches.push(id);
      else names.set(name, [id]);
    }
    const stageNames = new Map<string, string>();
    const usedLabels = new Set(names.keys());
    for (const [name, ids] of names) {
      let number = 1;
      for (const id of ids) {
        let label = name;
        if (ids.length > 1) {
          do {
            label = `${name} (${number++})`;
          } while (usedLabels.has(label));
          usedLabels.add(label);
        }
        stageNames.set(id, label);
      }
    }
    stageCount.textContent = `${active.length} of ${STAGE_CAPACITY} Characters on Stage`;
    backstageCount.textContent = backstage.length
      ? `${backstage.length} waiting`
      : 'No Characters waiting';
    clear.disabled = active.length === 0;
    stageList.replaceChildren(
      ...active.map((character) =>
        row(character, active, room.spotlight_character_id, stageNames),
      ),
    );
    backstageList.replaceChildren(
      ...backstage.map((character) => row(character, active, null, stageNames)),
    );
  }

  function row(
    character: Character,
    active: Character[],
    spotlightId: string | null,
    stageNames: ReadonlyMap<string, string>,
  ) {
    const item = document.createElement('li');
    const thumbnail = document.createElement('img');
    thumbnail.src = character.texture_url;
    thumbnail.alt = '';
    thumbnail.loading = 'lazy';
    const name = document.createElement('strong');
    name.textContent = stageNames.get(character.id) ?? character.name;
    const actions = document.createElement('div');
    actions.className = 'host-actions';
    const id = character.id;

    if (character.slot !== null) {
      const spotlight = spotlightId === id;
      actions.append(
        button(
          'Send Backstage',
          () => void mutate({ action: 'send_backstage', id }),
        ),
        button(
          spotlight ? 'Remove spotlight' : 'Spotlight',
          () => void mutate({ action: 'spotlight', id: spotlight ? null : id }),
        ),
      );
    } else {
      const replacement = document.createElement('select');
      const bring = button(
        'Bring on Stage',
        () =>
          void mutate({
            action: 'bring_on_stage',
            id,
            replace_id: replacement.value || undefined,
          }),
      );
      if (active.length === STAGE_CAPACITY) {
        const label = document.createElement('label');
        label.textContent = 'Replace on Stage';
        replacement.append(new Option('Select a Character', ''));
        for (const other of active)
          replacement.append(new Option(stageNames.get(other.id), other.id));
        bring.disabled = true;
        replacement.addEventListener('change', () => {
          bring.disabled = !replacement.value;
        });
        label.append(replacement);
        actions.append(label);
      }
      actions.append(bring);
    }
    const remove = button('Delete', () => {
      if (window.confirm(`Delete ${character.name} and its Drawing and Rig?`)) {
        void mutate({ action: 'delete', id });
      }
    });
    remove.className = 'host-delete';
    actions.append(remove);
    item.append(thumbnail, name, actions);
    return item;
  }

  type Login = { pin: string };
  login.addEventListener('submit', async (event) => {
    event.preventDefault();
    unlock.disabled = true;
    status.textContent = '';
    try {
      const response = await request('/api/host/session', { pin: pin.value });
      if (!response.ok) throw new Error(await response.text());
      const session: { token: string } = await response.json();
      token = session.token;
      sessionStorage.setItem(tokenKey, token);
      login.reset();
      await refresh();
    } catch (error) {
      reportError(error);
    } finally {
      unlock.disabled = false;
    }
  });

  mode.addEventListener(
    'change',
    () =>
      void mutate({ action: 'show_mode', show_mode: mode.value as ShowMode }),
  );
  track.addEventListener(
    'change',
    () => void mutate({ action: 'track', track: track.value as Track }),
  );
  backdrop.addEventListener(
    'change',
    () =>
      void mutate({ action: 'backdrop', backdrop: backdrop.value as ShowMode }),
  );
  play.addEventListener(
    'click',
    () => void mutate({ action: 'playback', playing: !trackPlaying }),
  );
  birthday.addEventListener('input', () => {
    editingBirthday = true;
  });
  birthday.addEventListener('submit', (event) => {
    event.preventDefault();
    void mutate({
      action: 'birthday',
      name: birthdayName.value,
      age: birthdayAge.value === '' ? null : birthdayAge.valueAsNumber,
    });
  });
  retry.addEventListener('click', () => {
    if (retryDelete) void mutate(retryDelete);
  });
  clear.addEventListener('click', () => void mutate({ action: 'clear_stage' }));
  nameplates.addEventListener(
    'change',
    () =>
      void mutate({ action: 'overlays', show_nameplates: nameplates.checked }),
  );
  qr.addEventListener(
    'change',
    () => void mutate({ action: 'overlays', show_qr: qr.checked }),
  );

  const disconnect = connectRoomSocket(
    (connection) => {
      if (connection !== 'Live') status.textContent = connection;
      else if (status.textContent === 'Reconnecting…') status.textContent = '';
    },
    (room) => {
      if (room.pin_required && !token) showLogin();
      else void refresh();
    },
  );
  return () => {
    lifetime.abort();
    disconnect();
  };
}
