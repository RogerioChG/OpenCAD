#!/usr/bin/env python3
"""Sequential native + real-I/O proof for one coordinated build slot.

Run through run_validation.py to capture Brasília, sources and both results.
No command runs merely by preparing this file; execute only in the granted slot.
"""
import json
from pathlib import Path
import subprocess
import sys

source = Path(__file__).resolve().parent
repo = source.parents[3]
commands = [
    ["cargo", "test", "--locked", "--offline", "-p", "ocs_session", "--test",
     "mechanical_f0_io", "--", "--nocapture", "--test-threads=1"],
    [sys.executable, str(source / "run_real_io.py")],
]
results = []
for command in commands:
    print("F0_EXEC " + json.dumps(command), flush=True)
    result = subprocess.call(command, cwd=repo)
    results.append(result)
    print("F0_EXIT " + str(result), flush=True)
print("F0_SUITE " + json.dumps({"native_exit": results[0], "real_io_exit": results[1]}), flush=True)
raise SystemExit(0 if all(result == 0 for result in results) else 1)
