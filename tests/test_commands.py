"""CLI process tests using a fake Docker executable; never stop real services."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class CommandTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='rustapp commands ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        shutil.copy2(ROOT / 'rustapp', self.root / 'rustapp')
        shutil.copytree(ROOT / 'scripts', self.root / 'scripts', ignore=shutil.ignore_patterns('__pycache__'))
        for name in ('compose.yaml', 'compose.dev.yaml'):
            (self.root / name).write_text('services: {}\n')
        bin_dir = self.root / 'bin'
        bin_dir.mkdir()
        docker = bin_dir / 'docker'
        docker.write_text(f'#!{sys.executable}\n' + '''import json, os, sys
with open(os.environ['DOCKER_CALLS'], 'a') as out:
    out.write(json.dumps({'args': sys.argv[1:], 'cwd': os.getcwd()}) + '\\n')
if os.environ.get('FAIL_AT') in sys.argv[1:]:
    sys.exit(17)
if 'ps' in sys.argv[1:]:
    print(os.environ.get('DOCKER_STATE', ''))
''')
        docker.chmod(0o755)
        self.calls = self.root / 'calls.jsonl'
        self.env = dict(os.environ, PATH=str(bin_dir), DOCKER_CALLS=str(self.calls))

    def run_cli(self, *args, code=0, **env):
        result = subprocess.run([sys.executable, str(self.root / 'rustapp'), *args],
                                cwd='/tmp', env=dict(self.env, **env), text=True, capture_output=True)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        calls = [json.loads(line) for line in self.calls.read_text().splitlines()] if self.calls.exists() else []
        for call in calls:
            self.assertEqual(call['cwd'], str(self.root))
        if self.calls.exists():
            self.calls.unlink()
        return result, [call['args'] for call in calls]

    def test_modes_and_safe_down(self):
        for name, config in [('up', 'compose.yaml'), ('serve', 'compose.dev.yaml')]:
            _, calls = self.run_cli(name)
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0][1:3], ['-f', str(self.root / config)])
            self.assertIn('--wait', calls[0])
            self.assertIn('--build', calls[0])
        for state, config in [
            (json.dumps([{'Service': 'app', 'State': 'exited'}]), 'compose.dev.yaml'),
            ('{"Service":"api1"}\n{"Service":"db"}', 'compose.yaml'),
        ]:
            _, calls = self.run_cli('down', DOCKER_STATE=state)
            self.assertEqual(calls[-1][-2:], ['down', '--remove-orphans'])
            self.assertIn(str(self.root / config), calls[-1])
            self.assertNotIn('--volumes', calls[-1])
            self.assertNotIn('-v', calls[-1])

    def test_failure_code_and_migration_short_circuit(self):
        _, calls = self.run_cli('migrate', code=17, FAIL_AT='up')
        self.assertEqual(len(calls), 1, 'Do not run migration when DB startup fails')
        self.run_cli('test', code=17, FAIL_AT='cargo')

    def test_shell_requires_running_dev_and_preserves_arguments(self):
        self.run_cli('shell', code=1, DOCKER_STATE='[{"Service":"api1","State":"running"}]')
        self.run_cli('shell', code=1, DOCKER_STATE='[{"Service":"app","State":"exited"}]')
        _, calls = self.run_cli('shell', '--', 'printf', '%s', 'hello; $(not-a-shell)',
                               DOCKER_STATE='[{"Service":"app","State":"running"}]')
        self.assertEqual(calls[-1][-4:], ['app', 'printf', '%s', 'hello; $(not-a-shell)'])
        self.assertIn('-T', calls[-1])

    def test_fmt_preserves_host_ownership_and_check_is_read_only(self):
        _, calls = self.run_cli('fmt')
        self.assertIn(f'{os.getuid()}:{os.getgid()}', calls[-1])
        self.assertIn(f'{self.root}:/app:rw', calls[-1])
        _, calls = self.run_cli('fmt', '--check')
        self.assertNotIn('--volume', calls[-1])
        self.assertEqual(calls[-1][-2:], ['--', '--check'])

    def test_tools_use_one_off_container_without_publishing_ports(self):
        for command in ('build', 'clean', 'check', 'test', 'clippy', 'migrate'):
            _, calls = self.run_cli(command)
            self.assertIn('--rm', calls[-1])
            self.assertIn('--no-deps', calls[-1])
            self.assertNotIn('--service-ports', calls[-1])
            self.assertNotIn('--remove-orphans', calls[-1])
        _, calls = self.run_cli('migrate')
        self.assertEqual(calls[-1][-3:], ['app', '--', 'migrate'])

    def test_logs_detects_stack_and_invalid_options_do_nothing(self):
        _, calls = self.run_cli('logs', '-f', 'app', '--tail', '25',
                               DOCKER_STATE='[{"Service":"app"}]')
        self.assertEqual(calls[-1][-5:], ['logs', '--tail', '25', '--follow', 'app'])
        for command in [('down', '--volumes'), ('logs', '--tail', '-1'), ('build', '--bad')]:
            _, calls = self.run_cli(*command, code=2)
            self.assertEqual(calls, [])


if __name__ == '__main__':
    unittest.main()
