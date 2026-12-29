"""Compatibility entry point; use ./rustapp make:module for new modules."""
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
raise SystemExit(subprocess.call([
    sys.executable, str(root / 'rustapp'), 'make:module', *sys.argv[1:]
]))
