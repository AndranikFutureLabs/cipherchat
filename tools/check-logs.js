const https = require('https');
const fs = require('fs');
const token = fs.readFileSync('C:\\AI\\CipherChat\\.github-token', 'utf8').trim().split(/\r?\n/)[0].trim();
function get(rawUrl) {
  return new Promise((res, rej) => {
    const u = new URL(rawUrl);
    const r = https.request({ hostname: u.hostname, path: u.pathname + u.search, method: 'GET', headers: {
      'Authorization': `Bearer ${token}`, 'User-Agent': 'cc' }, timeout: 60000 }, rs => {
      if (rs.statusCode >= 300 && rs.statusCode < 400 && rs.headers.location) {
        get(rs.headers.location).then(res, rej); return;
      }
      let d = ''; rs.on('data', c => d += c); rs.on('end', () => res(d));
    });
    r.on('error', rej); r.end();
  });
}
(async () => {
  const jobs = JSON.parse(await get('https://api.github.com/repos/AndranikFutureLabs/cipherchat/actions/runs/51558446049/jobs')).jobs;
  for (const j of jobs.filter(j => j.conclusion === 'failure')) {
    const log = await get(j.url + '/logs');
    const lines = log.split('\n').filter(l => /error(\[|:)|undefined reference|Package .* was not found|failed to run/i.test(l));
    console.log(`=== ${j.name} ===`);
    console.log(lines.slice(0, 10).join('\n').slice(0, 3000));
  }
})();
