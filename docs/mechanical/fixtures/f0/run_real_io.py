#!/usr/bin/env python3
"""Reproducible combined consumer; manifests/build output stay outside the repo.

Usage: python3 docs/mechanical/fixtures/f0/run_real_io.py
OCS_F0_EVIDENCE_DIR controls generated drawings/snapshots. Cargo uses the root
target by default; CARGO_TARGET_DIR can select an isolated build cache.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess

source = Path(__file__).resolve().parent
repo = source.parents[3]
harness = Path(os.environ.get("OCS_F0_HARNESS_DIR", "/tmp/opencad-f0-io-harness"))
harness.mkdir(parents=True, exist_ok=True)
quote = lambda path: json.dumps(str(path))
manifest = f'''[package]
name = "opencad-f0-real-io-proof"
version = "0.0.0"
edition = "2021"
publish = false
[workspace]
[dependencies]
ocs_io = {{ path = {quote(repo / "crates/ocs_io")} }}
ocs_session = {{ path = {quote(repo / "crates/ocs_session")} }}
ocs_mechanical = {{ path = {quote(repo / "crates/ocs_mechanical")} }}
serde_json = "1"
document = {{ package = "opencaddocument", git = "https://github.com/HakanSeven12/opencaddocument.git", rev = "78f2bc0290c30343117badc47340607285927048", features = ["serde", "mline-pilot"] }}
[[test]]
name = "mechanical_f0_real_io"
path = {quote(source / "io_harness.rs")}
'''
# Preserve the checkout's codec/UI patch resolution and compilation profiles.
# Omitting these would test another iced source and rebuild optimized codec
# dependencies with a different profile despite copying Cargo.lock.
root_manifest = (repo / "Cargo.toml").read_text()
patch_start = root_manifest.index("[patch.")
patch_end = root_manifest.index("[target.", patch_start)
profile_start = root_manifest.index("[profile.dev]")
profile_end = root_manifest.index("[profile.release]", profile_start)
patches = root_manifest[patch_start:patch_end]
# A standalone workspace must carry the root's git patches too, including
# the exact vendored codec, with its path resolved from the original root.
patches = patches.replace('path = "vendor/acadrust"', 'path = ' + quote(repo / "vendor/acadrust"))
manifest += patches
manifest += root_manifest[profile_start:profile_end]
(harness / "Cargo.toml").write_text(manifest)
# Seed the exact checkout resolutions; Cargo adds only the standalone consumer
# and any dependency reachable here but not enabled in the application lock.
shutil.copyfile(repo / "Cargo.lock", harness / "Cargo.lock")
environment = os.environ.copy()
environment.setdefault("CARGO_TARGET_DIR", str(repo / "target"))
raise SystemExit(subprocess.call([
    "cargo", "test", "--offline", "--manifest-path", str(harness / "Cargo.toml"),
    "--test", "mechanical_f0_real_io", "--", "--nocapture", "--test-threads=1",
], env=environment))
