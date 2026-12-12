export function mountJoin(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="panel-shell">
      <div class="card">
        <h1>Join Birthday Bash</h1>
        <p>Draw your character on plain light paper with a dark marker.</p>
      </div>
    </main>
  `;
  return () => {};
}
