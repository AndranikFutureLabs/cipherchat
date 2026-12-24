const https = require('https');
const fs = require('fs');
const token = fs.readFileSync('C:\\AI\\CipherChat\\.github-token', 'utf8').trim().split(/\r?\n/)[0].trim();
function req(method, path) {
  return new Promise((res, rej) => {
    const r = https.request({ hostname: 'api.github.com', path, method, headers: {
      Authorization: `Bearer ${token}`, 'User-Agent': 'cc', 'Accept': 'application/vnd.github+json' }, timeout: 30000 }, rs => {
      let d = ''; rs.on('data', c => d += c); rs.on('end', () => res({ code: rs.statusCode, body: d }));
    });
    r.on('error', rej); r.end();
  });
}
(async () => {
  const rels = (await req('GET', '/repos/AndranikFutureLabs/cipherchat/releases')).body;
  for (const r of JSON.parse(rels)) {
    for (const a of r.assets) {
      if (a.name.includes('vv0')) {
        console.log('deleting', a.name, '->', (await req('DELETE', `/repos/AndranikFutureLabs/cipherchat/releases/assets/${a.id}`)).code);
      }
    }
  }
})();
