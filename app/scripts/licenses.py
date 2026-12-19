"""앱에 들어간 오픈소스의 라이선스 글을 모아 src-tauri/THIRD_PARTY_LICENSES.txt를 만든다. 배포 스크립트가 부른다."""
import collections, json, pathlib, subprocess
root = pathlib.Path(__file__).resolve().parent.parent / 'src-tauri'
meta = json.loads(subprocess.run(['cargo', 'metadata', '--locked', '--format-version', '1', '--filter-platform', 'aarch64-apple-darwin'],
                                 cwd=root, capture_output=True, text=True, check=True).stdout)
packs = {p['id']: p for p in meta['packages']}
nodes = {n['id']: n for n in meta['resolve']['nodes']}
own = meta['resolve']['root']
seen, todo = set(), [own]
while todo:  # 앱에 실제로 들어가는 것만. 시험할 때만 쓰는 것은 뺀다.
    i = todo.pop()
    if i in seen: continue
    seen.add(i)
    todo += [d['pkg'] for d in nodes[i]['deps'] if any(k['kind'] != 'dev' for k in d['dep_kinds'])]
texts, rest = collections.defaultdict(list), []
for p in sorted((packs[i] for i in seen if i != own), key=lambda p: p['name']):
    here = pathlib.Path(p['manifest_path']).parent
    files = sorted(f for f in here.iterdir() if f.is_file() and f.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'COPYRIGHT', 'UNLICENSE')) and f.suffix != '.rs')
    name = f"{p['name']} {p['version']} ({p['license']}) {p['repository'] or ''}".strip()
    for f in files: texts[f.read_text(errors='replace').strip()].append(name)
    if not files: rest.append(f"{name}\n  {', '.join(p['authors'])}".rstrip())
out = ['CaptureDrive uses the open source software below.', 'SQLite (public domain) https://sqlite.org']
if rest: out.append('No separate license file in the package:\n' + '\n'.join(rest))
out += ['\n'.join(dict.fromkeys(names)) + '\n\n' + text for text, names in texts.items()]
(root / 'THIRD_PARTY_LICENSES.txt').write_text(('\n\n' + '=' * 78 + '\n\n').join(out) + '\n')
print(f'라이선스 {len(seen) - 1}개, 글 {len(texts)}개, 글이 따로 없는 것 {len(rest)}개')
