#!/usr/bin/env python3
"""Run deterministic parser probes with CPU/stack/wall/RSS/output limits (plus DATA/AS on Linux)."""
from pathlib import Path
import os
import resource
import signal
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
subprocess.run(['cargo', 'build', '--locked', '-p', 'channelkit-wire-probe'], cwd=ROOT, check=True)

def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))
    resource.setrlimit(resource.RLIMIT_STACK, (4 * 1024**2, 4 * 1024**2))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    if sys.platform.startswith('linux'):
        resource.setrlimit(resource.RLIMIT_DATA, (256 * 1024**2, 256 * 1024**2))
        resource.setrlimit(resource.RLIMIT_AS, (1024 * 1024**2, 1024 * 1024**2))

process = subprocess.Popen([str(ROOT / 'target/debug/channelkit-wire-probe')], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True, preexec_fn=limits)
output = bytearray()
failed = []

def kill(reason):
    failed.append(reason)
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass

def drain():
    while chunk := process.stdout.read(4096):
        remaining = 64 * 1024 - len(output)
        output.extend(chunk[:max(remaining, 0)])
        if len(chunk) > remaining:
            kill('output limit exceeded')

thread = threading.Thread(target=drain, daemon=True)
thread.start()
started = time.monotonic()
try:
    while process.poll() is None:
        if time.monotonic() - started > 30:
            kill('wall limit exceeded')
            break
        # Linux DATA/AS bound allocations; the RSS watchdog enforces resident use on macOS.
        rss = subprocess.run(['ps', '-o', 'rss=', '-p', str(process.pid)], capture_output=True, text=True, timeout=2)
        if rss.returncode == 0 and rss.stdout.strip() and int(rss.stdout.strip()) > 256 * 1024:
            kill('RSS limit exceeded')
            break
        time.sleep(.05)
    status = process.wait()
finally:
    if process.poll() is None:
        kill('probe controller interrupted')
        process.wait(timeout=5)
thread.join(timeout=2)
if thread.is_alive():
    kill('output drain failed')
print(output.decode(errors='replace'), end='')
if failed or status != 0:
    raise SystemExit(f'Probe FAILED: exit={status}; controls={failed}')
print('Probe CPU/RSS/stack/wall/output controls PASS (Linux also DATA/AS)')
