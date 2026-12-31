"""Exercise generation in disposable copies; never add modules to the real project."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class GeneratorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='rustapp-cli-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for folder in ('src', 'migrations', 'web', 'scripts'):
            shutil.copytree(ROOT / folder, self.root / folder,
                            ignore=shutil.ignore_patterns('node_modules', 'public'))
        for name in ('Cargo.toml', 'Cargo.lock', 'rustapp'):
            shutil.copy2(ROOT / name, self.root / name)

    def run_cli(self, *args, success=True, env=None):
        result = subprocess.run([sys.executable, str(self.root / 'rustapp'), *args],
                                cwd=self.root, capture_output=True, text=True, env=env)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result

    def snapshot(self):
        return {str(p.relative_to(self.root)): p.read_bytes()
                for p in self.root.rglob('*') if p.is_file()}

    def test_dry_run_and_rejections_leave_existing_files_untouched(self):
        before = self.snapshot()
        self.run_cli('make:module', 'suppliers', '--dry-run')
        self.assertEqual(before, self.snapshot())
        for name in ('items', 'api', 'assets', 'js', '../bad', 'match', 'auth', 'users', 'login', 'register', 'dashboard'):
            self.run_cli('make:module', name, success=False)
            self.assertEqual(before, self.snapshot())
        self.run_cli('make:module', 'about', '--web', '--fields', 'qty:int', success=False)
        self.assertEqual(before, self.snapshot())
        self.run_cli('make:module', 'about', '--web', '--api', success=False)
        self.assertEqual(before, self.snapshot())

    def test_all_modes_and_repeated_registration(self):
        self.run_cli('make:module', 'suppliers', '--fields', 'name:string,qty:int,active:bool,price:bigint,note:text')
        self.run_cli('make:module', 'products', '--api', '--no-migration')
        self.run_cli('make:module', 'about', '--web')
        self.assertTrue((self.root / 'src/modules/suppliers/web.rs').exists())
        self.assertTrue((self.root / 'web/views/suppliers/index.html').exists())
        self.assertFalse((self.root / 'web/views/products').exists())
        self.assertFalse((self.root / 'src/modules/about/repository.rs').exists())
        self.assertEqual(len(list((self.root / 'migrations').glob('*_create_suppliers.sql'))), 1)
        self.assertFalse(list((self.root / 'migrations').glob('*_create_products.sql')))
        self.assertFalse(list((self.root / 'migrations').glob('*_create_about.sql')))
        before = self.snapshot()
        self.run_cli('make:module', 'suppliers', success=False)
        self.assertEqual(before, self.snapshot())
        if os.environ.get('RUSTAPP_CHECK_GENERATED'):
            with (self.root / 'src/routes/tests.rs').open('a') as out:
                out.write('''
#[tokio::test]
async fn generated_web_and_api_routes() {
    for path in ["/suppliers", "/about"] {
        let page = response("GET", path).await;
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()["content-type"], "text/html; charset=utf-8");
    }
    assert_eq!(response("GET", "/products").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(response("GET", "/api/about").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(status("POST", "/api/products", r#"{"name":""}"#).await, StatusCode::BAD_REQUEST);
    assert_eq!(status("POST", "/api/suppliers", r#"{"name":"","qty":1,"active":true,"price":20,"note":"ok"}"#).await, StatusCode::BAD_REQUEST);
}
''')
            env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / 'target/cli-tests'))
            subprocess.run(['cargo', 'test', '--locked', '--offline', '--bin', 'app'],
                           cwd=self.root, env=env, check=True)

    def test_conflicting_view_does_not_modify_routes(self):
        view = self.root / 'web/views/suppliers'
        view.mkdir()
        (view / 'index.html').write_text('Existing page')
        before = self.snapshot()
        self.run_cli('make:module', 'suppliers', success=False)
        self.assertEqual(before, self.snapshot())

    def test_failed_formatter_rolls_back_module_view_and_migration(self):
        bin_dir = self.root / 'bin'
        bin_dir.mkdir()
        formatter = bin_dir / 'rustfmt'
        formatter.write_text('#!/bin/sh\nexit 1\n')
        formatter.chmod(0o755)
        before = self.snapshot()
        self.run_cli('make:module', 'suppliers', success=False,
                     env=dict(os.environ, PATH=str(bin_dir)))
        self.assertEqual(before, self.snapshot())
        self.assertFalse((self.root / 'src/modules/suppliers').exists())
        self.assertFalse((self.root / 'web/views/suppliers').exists())


if __name__ == '__main__':
    unittest.main()
