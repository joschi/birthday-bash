export function mountHost(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="panel-shell">
      <div class="card">
        <h1>Host Director Console</h1>
        <p>Manage Show Modes, Stage slots, and Backstage Characters.</p>
      </div>
    </main>
  `;
  return () => {};
}
