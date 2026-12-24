const https = require('https');
const fs = require('fs');
const token = fs.readFileSync('C:\\AI\\CipherChat\\.github-token', 'utf8').trim().split(/\r?\n/)[0].trim();
function req(p) {
  return new Promise((res, rej) => {
    const r = https.request({ hostname: 'api.github.com', path: p, headers: { Authorization: `Bearer ${token}`, 'User-Agent': 'cc' }, timeout: 30000 }, rs => {
      let d = ''; rs.on('data', c => d += c); rs.on('end', () => res(JSON.parse(d)));
    });
    r.on('error', rej); r.end();
  });
}
(async () => {
  const runs = await req('/repos/AndranikFutureLabs/cipherchat/actions/runs?per_page=2');
  for (const r of runs.workflow_runs) {
    console.log(`run ${r.id} #${r.run_number} ${r.head_branch} attempt=${r.run_attempt} status=${r.status} concl=${r.conclusion}`);
    const jobs = await req(`/repos/AndranikFutureLabs/cipherchat/actions/runs/${r.id}/jobs`);
    for (const j of jobs.jobs) console.log(`  ${j.name}: ${j.status} ${j.conclusion || ''}`);
  }
})();
