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
  const rel = await req('/repos/AndranikFutureLabs/cipherchat/releases');
  const releases = JSON.parse(rel.body);
  for (const r of releases) {
    console.log(`Release: ${r.tag_name} draft=${r.draft} assets=${r.assets.length}`);
    for (const a of r.assets) console.log(`  asset: ${a.name} (${a.size} bytes) downloads=${a.download_count}`);
  }
  const runs = await req('/repos/AndranikFutureLabs/cipherchat/actions/runs?per_page=4');
  for (const r of JSON.parse(runs.body).workflow_runs) {
    console.log(`run #${r.run_number} ${r.head_branch} ${r.event} ${r.status} ${r.conclusion || ''}`);
  }
})();
