"""Jalankan selepas docker compose up -d --build."""
import json
import argparse
import time
import uuid
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError

parser = argparse.ArgumentParser()
parser.add_argument('--base-url', default='http://127.0.0.1:8080')
origin = parser.parse_args().base_url.rstrip('/')
base = origin + '/api'
for attempt in range(60):
    try:
        with urlopen(base + '/health', timeout=3) as r:
            print('Backend', r.read().decode())
        break
    except (URLError, TimeoutError):
        if attempt == 59:
            raise
        time.sleep(1)

for path, content_type in [('/', 'text/html'), ('/items', 'text/html'),
                           ('/style.css', 'text/css'), ('/assets/style.css', 'text/css'),
                           ('/alpine.js', 'javascript'), ('/js/items.js', 'javascript'),
                           ('/js/resource.js', 'javascript')]:
    with urlopen(origin + path, timeout=10) as response:
        assert response.status == 200, path
        assert content_type in response.headers['Content-Type'], path
        assert response.read(), path
for path, content_type in [('/not-found', 'text/html'), ('/api/not-found', 'application/json')]:
    try:
        urlopen(origin + path, timeout=10)
        raise AssertionError(f'{path} should return 404')
    except HTTPError as response:
        assert response.code == 404, path
        assert content_type in response.headers['Content-Type'], path
        response.close()
print('Web + assets + route isolation OK')


def call(method, path='', data=None, expected=200):
    body = json.dumps(data).encode() if data is not None else None
    req = Request(base + '/items' + path, body, {'Content-Type': 'application/json'}, method=method)
    try:
        response = urlopen(req, timeout=10)
    except HTTPError as err:
        response = err
    with response as r:
        raw = r.read()
        if r.status != expected:
            raise RuntimeError((method, path, r.status, raw))
        if raw and expected < 400:
            return json.loads(raw)


item = dict(sku='TEST-' + uuid.uuid4().hex[:12].upper(), name='Ujian CRUD', qty=3)
row = call('POST', '', item, 201)
path = '/' + str(row['id'])
try:
    assert call('GET', path) == row
    assert row in call('GET')
    call('POST', '', item, 409)
    call('PUT', path, dict(item, qty=-1), 400)
    changed = call('PUT', path, dict(item, qty=10))
    assert changed['qty'] == 10 and call('GET', path) == changed
finally:
    call('DELETE', path, expected=204)
call('GET', path, expected=404)
print('CRUD OK')
