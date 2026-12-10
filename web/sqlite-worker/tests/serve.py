"""Serve generated production/test workers on a dedicated localhost origin."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import argparse
import shutil
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument('--bundle-dir', type=Path, required=True)
parser.add_argument('--evidence-dir', type=Path, required=True)
parser.add_argument('--port', type=int, default=8128)
args = parser.parse_args()
evidence = args.evidence_dir.resolve()
evidence.mkdir(parents=True, exist_ok=True)

class Handler(SimpleHTTPRequestHandler):
    def do_POST(self):
        name = self.path.removeprefix('/evidence/')
        if not self.path.startswith('/evidence/') or '/' in name or '..' in name:
            self.send_error(400)
            return
        size = int(self.headers.get('Content-Length', '0'))
        if size > 20_000_000:
            self.send_error(413)
            return
        (evidence / name).write_bytes(self.rfile.read(size))
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'OK')

with tempfile.TemporaryDirectory(prefix='ocs-sqlite-browser-') as directory:
    app = Path(directory) / 'app'
    shutil.copytree(args.bundle_dir, app)
    for name in ('test.html', 'test.js', 'validation-worker.js', 'project.html', 'project.js', 'io-fault-control.js', 'fault-tests.js'):
        shutil.copy2(Path(__file__).parent / name, app / name)
    shutil.copy2(Path(__file__).resolve().parents[2] / 'ocs-electrical-project.js', app / 'ocs-electrical-project.js')
    print(f'Open http://localhost:{args.port}/app/test.html', flush=True)
    print('Call runTests(); reload then resumeTests(); runRecoveryTests() needs browser-tests build.', flush=True)
    ThreadingHTTPServer(('127.0.0.1', args.port), partial(Handler, directory=directory)).serve_forever()
