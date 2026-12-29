// Shared read-only listing for generated web + API modules.
// API values are always inserted as text, never HTML.
for (const section of document.querySelectorAll('[data-resource]')) {
  const status = section.querySelector('[data-status]');
  const reload = section.querySelector('[data-reload]');
  const body = section.querySelector('tbody');
  const columns = [...section.querySelectorAll('th')].map(th => th.textContent);
  async function load() {
    reload.disabled = true;
    status.textContent = 'Memuatkan…';
    try {
      const response = await fetch(section.dataset.resource, {
        headers: { Accept: 'application/json' },
      });
      if (!response.ok) throw new Error(await response.text());
      const rows = await response.json();
      const fragment = document.createDocumentFragment();
      for (const row of rows) {
        const tr = document.createElement('tr');
        for (const column of columns) {
          const td = document.createElement('td');
          td.textContent = String(row[column] ?? '');
          tr.append(td);
        }
        fragment.append(tr);
      }
      body.replaceChildren(fragment);
      status.textContent = `${rows.length} rekod`;
    } catch (error) {
      status.textContent = `Gagal memuatkan rekod: ${error.message}`;
    } finally {
      reload.disabled = false;
    }
  }
  reload.addEventListener('click', load);
  load();
}
