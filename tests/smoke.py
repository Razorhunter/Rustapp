"""Jalankan selepas docker compose up -d --build."""
import json
import time
import uuid
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError

base = 'http://127.0.0.1:8080/api'
for attempt in range(60):
    try:
        with urlopen(base + '/health', timeout=3) as r:
            print('Backend', r.read().decode())
        break
    except (URLError, TimeoutError):
        if attempt == 59:
            raise
        time.sleep(1)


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
