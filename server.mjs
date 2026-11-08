/**
 * Dependency-free localhost server for the WebGL research prototype.
 * It deliberately binds to 127.0.0.1, rather than exposing files on a LAN.
 * Run: npm start, then visit http://localhost:4173
 */
import http from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), 'web');
const type = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};
const port = Number(process.env.PORT || 4173);

http.createServer(async (req, res) => {
  try {
    const parsed = new URL(req.url, `http://localhost:${port}`);
    const requested = parsed.pathname === '/' ? '/index.html' : parsed.pathname;
    const absolute = path.resolve(root, '.' + decodeURIComponent(requested));
    if (!absolute.startsWith(root + path.sep)) {
      res.writeHead(403).end('Forbidden');
      return;
    }
    if (!(await stat(absolute)).isFile()) {
      res.writeHead(404).end('Not found');
      return;
    }
    const contents = await readFile(absolute);
    res.writeHead(200, { 'Content-Type': type[path.extname(absolute)] || 'application/octet-stream',
      'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    res.end(contents);
  } catch (err) {
    res.writeHead(err.code === 'ENOENT' ? 404 : 400).end('Not found');
  }
}).listen(port, '127.0.0.1', () => {
  console.log(`PlayStation Visual Lab: http://localhost:${port}`);
});
