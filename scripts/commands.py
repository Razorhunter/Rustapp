"""Docker-backed operations for the Rustapp CLI."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
DEV = 'compose.dev.yaml'
NORMAL = 'compose.yaml'


def compose(config):
    if not shutil.which('docker'):
        raise ValueError('Docker tidak ditemui. Pasang Docker Engine dan Compose v2.')
    if not (ROOT / config).is_file():
        raise ValueError(f'Fail {config} tidak ditemui.')
    return ['docker', 'compose', '-f', str(ROOT / config)]


def execute(command, capture=False):
    return subprocess.run(command, cwd=ROOT, check=True, text=True,
                          stdout=subprocess.PIPE if capture else None)


def containers():
    raw = execute(compose(DEV) + ['ps', '--all', '--format', 'json'], capture=True).stdout.strip()
    if not raw:
        return []
    # Compose versions emit either a JSON array or one JSON object per line.
    if raw.startswith('['):
        rows = json.loads(raw)
    else:
        rows = [json.loads(line) for line in raw.splitlines() if line.strip()]
    return [row for row in rows
            if 'com.docker.compose.oneoff=true' not in str(row.get('Labels', '')).lower()]


def active_config():
    return DEV if any(row.get('Service') == 'app' for row in containers()) else NORMAL


def cargo(command, writable=False):
    args = compose(DEV) + ['run', '--rm', '--no-deps', '--build']
    if not sys.stdin.isatty():
        args += ['-T']
    if writable:
        # rustfmt may replace files: keep their ownership with the host developer.
        args += ['--user', f'{os.getuid()}:{os.getgid()}', '--env', 'HOME=/tmp',
                 '--volume', f'{ROOT}:/app:rw']
    execute(args + ['app', 'cargo', *command])


def run(args):
    name = args.command
    if name in ('up', 'serve'):
        config = DEV if name == 'serve' else NORMAL
        command = ['up', '-d', '--remove-orphans', '--wait', '--wait-timeout', '300']
        if not args.no_build:
            command.append('--build')
        execute(compose(config) + command)
        print('Rustapp sedia: http://127.0.0.1:8080/items')
        if name == 'serve':
            print('Auto reload aktif. Log: ./rustapp logs -f app')
    elif name == 'down':
        execute(compose(active_config()) + ['down', '--remove-orphans'])
        print('Environment dihentikan. Volume database dikekalkan.')
    elif name == 'logs':
        command = ['logs', '--tail', str(args.tail)]
        if args.follow:
            command.append('--follow')
        if args.service:
            command.append(args.service)
        execute(compose(active_config()) + command)
    elif name == 'shell':
        if not any(row.get('Service') == 'app' and row.get('State') == 'running'
                   for row in containers()):
            raise ValueError('Container development belum berjalan. Jalankan ./rustapp serve dahulu.')
        command = args.shell_command
        if command[:1] == ['--']:
            command = command[1:]
        tty = [] if sys.stdin.isatty() else ['-T']
        execute(compose(DEV) + ['exec', *tty, 'app', *(command or ['bash'])])
    elif name == 'migrate':
        execute(compose(DEV) + ['up', '-d', '--wait', '--wait-timeout', '90', 'db'])
        cargo(['run', '--locked', '--bin', 'app', '--', 'migrate'])
    elif name == 'build':
        cargo(['build', '--locked', '--bin', 'app'] + (['--release'] if args.release else []))
    elif name == 'clean':
        # Keep the volume mount itself: removing it fails under read-only /app.
        execute(compose(DEV) + ['run', '--rm', '--no-deps', '--build', '-T',
                               'app', 'find', '/app/target', '-xdev', '-mindepth', '1', '-delete'])
        print('Hasil compile Rust dibersihkan. Volume dan database dikekalkan.')
    elif name == 'check':
        cargo(['check', '--locked', '--all-targets'])
    elif name == 'test':
        command = ['test', '--locked']
        if args.filter:
            command.append(args.filter)
        if args.nocapture:
            command += ['--', '--nocapture']
        cargo(command)
    elif name == 'fmt':
        cargo(['fmt', '--all'] + (['--', '--check'] if args.check else []), writable=not args.check)
    elif name == 'clippy':
        cargo(['clippy', '--locked', '--all-targets'] + (['--', '-D', 'warnings'] if args.strict else []))


def nonnegative(value):
    number = int(value)
    if number < 0:
        raise argparse.ArgumentTypeError('Nilai mesti sifar atau positif.')
    return number


def register(sub):
    descriptions = {
        'up': 'Bina dan start mod biasa (API + NGINX)',
        'down': 'Stop environment aktif; kekalkan volume database',
        'serve': 'Start development dengan auto reload',
        'build': 'Compile aplikasi dalam container development',
        'clean': 'Bersihkan hasil compile Rust dalam volume development',
        'check': 'Semak compilation error',
        'test': 'Jalankan unit test Rust',
        'fmt': 'Format source Rust menggunakan rustfmt',
        'clippy': 'Analisis kualiti kod Rust',
        'migrate': 'Jalankan migration tanpa membuka server web',
        'logs': 'Paparkan log environment aktif',
        'shell': 'Masuk container development yang sedang berjalan',
    }
    commands = {}
    for name, description in descriptions.items():
        command = sub.add_parser(name, help=description, description=description)
        command.set_defaults(operation=run)
        commands[name] = command
    for name in ('up', 'serve'):
        commands[name].add_argument('--no-build', action='store_true', help='Guna imej sedia ada')
    commands['build'].add_argument('--release', action='store_true', help='Compile versi optimized')
    commands['test'].add_argument('filter', nargs='?', help='Nama/pola ujian')
    commands['test'].add_argument('--nocapture', action='store_true', help='Paparkan output ujian')
    commands['fmt'].add_argument('--check', action='store_true', help='Semak format tanpa mengubah fail')
    commands['clippy'].add_argument('--strict', action='store_true', help='Anggap warning sebagai error')
    commands['logs'].add_argument('service', nargs='?', choices=('app', 'db', 'api1', 'api2', 'web', 'db-test', 'mailpit'))
    commands['logs'].add_argument('-f', '--follow', action='store_true')
    commands['logs'].add_argument('--tail', type=nonnegative, default=100)
    commands['shell'].add_argument('shell_command', nargs=argparse.REMAINDER, help='Pilihan: -- pwd')
