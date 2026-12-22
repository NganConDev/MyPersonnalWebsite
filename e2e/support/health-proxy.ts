// T063 (test-only): sits between web and the API on an isolated compose project. Every request is
// forwarded unchanged to the real API, except GET /api/v1/health/{live,ready}, which answer with
// the scripted state. Authentication is never stubbed. Set the state with
// `POST /__state?mode=<mode>` on the published loopback port.
import { createServer, request, type IncomingMessage, type ServerResponse } from 'node:http';

const upstream = new URL(process.env.UPSTREAM ?? 'http://api:8080');
const port = Number(process.env.PORT ?? 8099);
const modes = ['pass', 'pending', 'failed', 'incompatible', 'silent', 'garbage', 'slow'] as const;
type Mode = (typeof modes)[number];
let mode: Mode = 'pass';

function pass(req: IncomingMessage, res: ServerResponse, delay = 0) {
  setTimeout(() => {
    const out = request(
      {
        host: upstream.hostname,
        port: upstream.port,
        method: req.method,
        path: req.url,
        headers: req.headers,
      },
      (up) => {
        res.writeHead(up.statusCode ?? 502, up.headers);
        up.pipe(res);
      },
    );
    // The API is down: drop the connection, as the API itself would.
    out.on('error', () => res.destroy());
    req.pipe(out);
  }, delay);
}

function json(res: ServerResponse, status: number, body: unknown) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(body));
}

createServer((req, res) => {
  const url = new URL(req.url ?? '/', 'http://proxy.invalid');
  if (url.pathname === '/__state' && req.method === 'POST') {
    const next = url.searchParams.get('mode') as Mode;
    if (!modes.includes(next)) return json(res, 400, { modes });
    mode = next;
    return json(res, 200, { mode });
  }
  const health = req.method === 'GET' && /^\/api\/v1\/health\/(live|ready)$/.test(url.pathname);
  if (!health || mode === 'pass') return pass(req, res);
  const ready = url.pathname.endsWith('/ready');
  switch (mode) {
    case 'silent':
      return res.destroy();
    case 'garbage':
      res.writeHead(200, { 'content-type': 'text/html' });
      return res.end('<html>not json</html>');
    case 'slow':
      return pass(req, res, 2000);
    default:
      if (!ready) return pass(req, res);
      return json(res, 503, {
        status: 'not_ready',
        checks: { database: 'ok', migrations: mode },
        version: 'scripted',
      });
  }
}).listen(port, () => console.log(`health-proxy on ${port} -> ${upstream.origin}`));
