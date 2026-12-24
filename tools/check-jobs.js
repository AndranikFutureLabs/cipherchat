const https = require('https');
const fs = require('fs');
const token = fs.readFileSync('C:\\AI\\CipherChat\\.github-token', 'utf8').trim().split(/\r?\n/)[0].trim();
function req(path) {
  return new Promise((res, rej) => {
    const r = https.request({ hostname: 'api.github.com', path, method: 'GET', headers: {
      'Authorization': `Bearer ${token}`, 'User-Agent': 'cc', 'Accept': 'application/vnd.github+json' }, timeout: 30000 }, rs => {
      let d = ''; rs.on('data', c => d += c); rs.on('end', () => res({ code: rs.statusCode, body: d }));
    });
    r.on('error', rej); r.end();
  });
}
(async () => {
  const jobs = await req('/repos/AndranikFutureLabs/cipherchat/actions/runs/51558446049/jobs');
  for (const j of JSON.parse(jobs.body).jobs) {
    console.log(`job: ${j.name} -> ${j.conclusion}`);
    for (const s of j.steps || []) if (s.conclusion === 'failure') console.log(`  failed step: ${s.name}`);
  }
})();
