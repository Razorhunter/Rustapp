"""End-to-end auth against local Compose + Mailpit. Creates/deletes one test user.
Run: python3 tests/auth_smoke.py (requires Docker access and the dev stack).
Never use against production. Only Mailpit captures the test email.
"""
import hashlib
import http.cookiejar
import json
from pathlib import Path
import re
import subprocess
import uuid
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
BASE = 'http://127.0.0.1:8080'
MAIL = 'http://127.0.0.1:8025'
email = f'auth-smoke-{uuid.uuid4().hex}@example.test'
password = 'Test password 12345!'
new_password = 'Changed password 67890!'


def client():
    jar = http.cookiejar.CookieJar()
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))


def call(browser, path, payload=None, expected=200, csrf=True, bearer=None, method=None):
    headers = {'Content-Type': 'application/json'}
    if csrf:
        headers['X-Requested-With'] = 'Rustapp'
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    request = urllib.request.Request(BASE + path, method=method, data=None if payload is None else json.dumps(payload).encode(), headers=headers)
    try:
        response = browser.open(request, timeout=30)
    except urllib.error.HTTPError as error:
        response = error
    data = response.read().decode()
    assert response.status == expected, (path, response.status, data)
    return json.loads(data) if 'application/json' in response.headers.get('Content-Type', '') else data


def sql(statement):
    result = subprocess.run(['docker', 'compose', '-f', str(ROOT/'compose.dev.yaml'), 'exec', '-T', 'db', 'psql', '-U', 'stok', '-d', 'stok', '-At', '-v', 'ON_ERROR_STOP=1', '-c', statement], check=True, text=True, capture_output=True)
    return result.stdout.strip()


def reset_token():
    messages = json.load(urllib.request.urlopen(MAIL + '/api/v1/messages'))
    for message in messages['messages']:
        if any(to['Address'] == email for to in message['To']):
            detail = json.load(urllib.request.urlopen(MAIL + '/api/v1/message/' + message['ID']))
            match = re.search(r'/reset-password#token=([a-f0-9]{64})', detail['Text'])
            if match:
                return match[1]
    raise AssertionError('No reset email received in Mailpit')


user_id = None
try:
    browser, other = client(), client()
    call(browser, '/api/auth/me', expected=401)
    call(browser, '/api/auth/login', {'email': email, 'password': password}, expected=403, csrf=False)
    registered = call(browser, '/api/auth/register', {'name': 'Auth smoke', 'email': email, 'password': password, 'password_confirmation': password}, expected=201)
    user_id = int(registered['id'])
    assert call(browser, '/api/auth/me')['email'] == email
    assert 'Auth smoke' not in call(browser, '/dashboard')  # user data is loaded safely via JSON
    assert sql(f'SELECT password_hash FROM users WHERE id={user_id}').startswith('$argon2id$')
    call(other, '/api/auth/register', {'name': 'Duplicate', 'email': email.upper(), 'password': password, 'password_confirmation': password}, expected=422)
    call(other, '/api/auth/login', {'email': email, 'password': 'wrong password'}, expected=401)
    call(other, '/api/auth/login', {'email': email, 'password': password})
    api = client()
    endpoint = '/api/auth/token'
    profile = endpoint + '/me'
    credentials = {'email': email, 'password': password}
    call(browser, profile, expected=401)
    call(api, profile, bearer='invalid', expected=401)
    call(api, endpoint, dict(credentials, password='wrong'), expected=401, csrf=False)
    issued = call(api, endpoint, credentials, csrf=False)
    assert issued['token_type'] == 'Bearer' and issued['expires_in'] == 43200
    key = issued['access_token']
    assert sql(f'SELECT token_hash FROM api_tokens WHERE user_id={user_id}') == hashlib.sha256(key.encode()).hexdigest()
    assert call(api, profile, bearer=key)['id'] == user_id
    call(api, '/api/auth/me', bearer=key, expected=401)
    call(api, endpoint, method='DELETE', bearer=key, csrf=False, expected=204)
    call(api, profile, bearer=key, expected=401)
    assert call(browser, '/api/auth/me')['id'] == user_id
    key = call(api, endpoint, credentials, csrf=False)['access_token']
    sql(f"UPDATE api_tokens SET expires_at=now()-interval '1 second' WHERE user_id={user_id}")
    call(api, profile, bearer=key, expected=401)
    key = call(api, endpoint, credentials, csrf=False)['access_token']
    first = call(browser, '/api/auth/forgot-password', {'email': email})
    unknown = call(browser, '/api/auth/forgot-password', {'email': 'unknown-' + email})
    assert first == unknown
    token = reset_token()
    assert sql(f'SELECT token_hash FROM password_reset_tokens WHERE user_id={user_id}') == hashlib.sha256(token.encode()).hexdigest()
    payload = {'token': token, 'password': new_password, 'password_confirmation': new_password}
    sql(f"UPDATE password_reset_tokens SET expires_at=now()-interval '1 second' WHERE user_id={user_id}")
    call(browser, '/api/auth/reset-password', payload, expected=422)
    call(browser, '/api/auth/forgot-password', {'email': email})
    payload['token'] = reset_token()
    assert payload['token'] != token
    call(browser, '/api/auth/reset-password', payload)
    call(api, profile, bearer=key, expected=401)
    call(browser, '/api/auth/reset-password', payload, expected=422)
    call(browser, '/api/auth/me', expected=401)
    call(other, '/api/auth/me', expected=401)
    call(browser, '/api/auth/login', {'email': email, 'password': password}, expected=401)
    call(browser, '/api/auth/login', {'email': email, 'password': new_password})
    call(browser, '/api/auth/logout', {})
    call(browser, '/api/auth/me', expected=401)
    for attempt in range(2):
        call(browser, '/api/auth/login', {'email': email, 'password': 'wrong'}, expected=401)
    call(browser, '/api/auth/login', {'email': email, 'password': 'wrong'}, expected=429)
    print('PASS: Bearer auth, register, duplicate, login, CSRF, dashboard, SMTP reset, expiry, one-use token, session revocation, logout, throttle')
finally:
    if user_id is not None:
        sql(f'DELETE FROM users WHERE id={user_id}')
    # Remove only rate-limit entries for this generated test identity.
    keys = [hashlib.sha256(key.encode()).hexdigest() for key in [f'login:{email}', f'forgot:{email}', f'forgot:unknown-{email}']]
    sql('DELETE FROM auth_rate_limits WHERE key IN (' + ','.join("'"+key+"'" for key in keys) + ')')
