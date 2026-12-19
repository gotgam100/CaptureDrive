// 앱이 새 버전을 알아보는 latest.json: node latest.mjs <버전> <업데이트 파일> <바뀐 점> <받을 주소>
import { readFileSync } from 'node:fs';
const [version, file, notes, url] = process.argv.slice(2);
const p = { signature: readFileSync(file + '.sig', 'utf8').trim(), url };
console.log(JSON.stringify({ version, notes: readFileSync(notes, 'utf8').trim(), pub_date: new Date().toISOString(), platforms: { 'darwin-aarch64': p, 'darwin-x86_64': p } }, null, 2));
