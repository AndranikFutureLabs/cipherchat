// GitHub API helper via Node (OpenSSL TLS)
// usage: node gh-api.js <METHOD> <path> [jsonBody]
const https = require('https');
const fs = require('fs');

const token = fs.readFileSync('C:\\AI\\CipherChat\\.github-token', 'utf8').trim().split(/\r?\n/)[0].trim();
const [,, method = 'GET', path = '/', bodyArg] = process.argv;
const body = bodyArg && bodyArg.startsWith('@') ? fs.readFileSync(bodyArg.slice(1), 'utf8') : bodyArg;

const req = https.request({
  hostname: 'api.github.com',
  path,
  method,
  headers: {
    'Authorization': `Bearer ${token}`,
    'User-Agent': 'cipherchat-setup',
    'Accept': 'application/vnd.github+json',
    'Content-Length': body ? Buffer.byteLength(body) : 0,
  },
  timeout: 30000,
}, res => {
  let data = '';
  res.on('data', c => data += c);
  res.on('end', () => {
    console.log(`HTTP:${res.statusCode}`);
    console.log(data.slice(0, 3000));
  });
});
req.on('error', e => { console.error('ERR:', e.message); process.exit(1); });
req.on('timeout', () => { req.destroy(); console.error('ERR: timeout'); process.exit(1); });
if (body) req.write(body);
req.end();
