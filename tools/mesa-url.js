const https = require('https');
function get(url, headers = {}) {
  return new Promise((res, rej) => {
    const u = new URL(url);
    const r = https.request({ hostname: u.hostname, path: u.pathname + u.search, method: 'GET',
      headers: { 'User-Agent': 'cc', ...headers }, timeout: 120000 }, rs => {
      if (rs.statusCode >= 300 && rs.statusCode < 400 && rs.headers.location) {
        get(rs.headers.location, headers).then(res, rej); return;
      }
      const chunks = [];
      rs.on('data', c => chunks.push(c));
      rs.on('end', () => res({ status: rs.statusCode, body: Buffer.concat(chunks) }));
    });
    r.on('error', rej); r.end();
  });
}
(async () => {
  const rel = await get('https://api.github.com/repos/pal1000/mesa-dist-win/releases/latest');
  const data = JSON.parse(rel.body.toString());
  const asset = data.assets.find(a => a.name.includes('release-msvc') && a.name.includes('x64') && a.name.endsWith('.7z'));
  console.log('asset:', asset.name, asset.size);
  console.log('url:', asset.browser_download_url);
})();
