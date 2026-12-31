(() => {
  'use strict';
  const page = document.body.dataset.authPage;
  const message = document.getElementById('auth-message');
  const show = (text, error = false) => {
    message.hidden = false;
    message.textContent = text;
    message.className = `mt-3 text-sm ${error ? 'text-rose-700' : 'text-teal-700'}`;
  };
  async function api(path, payload) {
    const response = await fetch(`/api/auth/${path}`, {
      method: payload === undefined ? 'GET' : 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'Rustapp' },
      body: payload === undefined ? undefined : JSON.stringify(payload),
    });
    const data = await response.json().catch(() => ({}));
    if (!response.ok) {
      const error = new Error(data.message || 'Permintaan gagal. Cuba lagi.');
      error.status = response.status;
      throw error;
    }
    return data;
  }
  if (page === 'dashboard') {
    api('me').then(user => {
      document.getElementById('user-name').textContent = user.name;
      document.getElementById('user-email').textContent = user.email;
    }).catch(error => {
      if (error.status === 401) location.replace('/login');
      else show(error.message, true);
    });
    document.getElementById('logout').addEventListener('click', async event => {
      event.target.disabled = true;
      try { await api('logout', {}); location.replace('/login'); }
      catch (error) { show(error.message, true); event.target.disabled = false; }
    });
    return;
  }
  // The token is in the URL fragment so it never enters HTTP access logs.
  const token = new URLSearchParams(location.hash.slice(1)).get('token') || '';
  if (page === 'reset-password') {
    history.replaceState(null, '', location.pathname);
    if (!/^[a-f0-9]{64}$/.test(token)) {
      show('Pautan reset tidak sah. Mohon pautan baharu.', true);
      document.getElementById('auth-submit').disabled = true;
    }
  }
  document.getElementById('auth-form').addEventListener('submit', async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const button = document.getElementById('auth-submit');
    const payload = Object.fromEntries(new FormData(form));
    if ('password_confirmation' in payload && payload.password !== payload.password_confirmation) {
      show('Pengesahan kata laluan tidak sepadan.', true); return;
    }
    if (page === 'reset-password') payload.token = token;
    button.disabled = true;
    message.hidden = true;
    try {
      const data = await api(page, payload);
      if (page === 'login' || page === 'register') { location.assign('/dashboard'); return; }
      form.reset();
      show(data.message);
      if (page === 'reset-password') {
        setTimeout(() => location.replace('/login'), 1800);
        return;
      }
    } catch (error) { show(error.message, true); }
    button.disabled = false;
  });
})();
