#!/usr/bin/env python3
"""Download and verify a stable GitHub release; never execute the installer automatically."""
import argparse, hashlib, json, pathlib, platform, re, tarfile, tempfile, urllib.request
p=argparse.ArgumentParser(); p.add_argument('repository',help='GitHub OWNER/REPO'); p.add_argument('--destination',type=pathlib.Path,default=pathlib.Path.home()/'Downloads'); a=p.parse_args()
if platform.system()!='Linux': p.error('Linux required')
if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+',a.repository): p.error('Expected OWNER/REPO')
arch=platform.machine()
if arch not in ('x86_64','aarch64'): p.error('Unsupported architecture')
asset=f'cinema-glow-linux-{arch}.tar.gz'
def get(url):
    return urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Cinema-Glow-Updater'}),timeout=60)
with get(f'https://api.github.com/repos/{a.repository}/releases/latest') as response: release=json.load(response)
tag=release['tag_name']
if not re.fullmatch(r'v[0-9]+\.[0-9]+\.[0-9]+',tag): raise SystemExit('Unexpected release tag')
a.destination.mkdir(parents=True,exist_ok=True); folder=pathlib.Path(tempfile.mkdtemp(prefix=f'Cinema-Glow-{tag}-',dir=a.destination))
for name in (asset,'SHA256SUMS.txt'):
    if sum(item['name']==name for item in release['assets'])!=1: raise SystemExit(f'Missing or ambiguous asset: {name}')
    with get(f'https://github.com/{a.repository}/releases/download/{tag}/{name}') as response, (folder/name).open('wb') as out:
        while chunk:=response.read(1024*1024): out.write(chunk)
lines=[m.group(1) for line in (folder/'SHA256SUMS.txt').read_text().splitlines() if (m:=re.fullmatch(r'([a-fA-F0-9]{64})\s+\*?'+re.escape(asset),line))]
if len(lines)!=1 or hashlib.sha256((folder/asset).read_bytes()).hexdigest()!=lines[0].lower(): raise SystemExit('Checksum mismatch')
with tarfile.open(folder/asset) as archive:
    for member in archive.getmembers():
        path=pathlib.PurePosixPath(member.name)
        if path.is_absolute() or '..' in path.parts or not (member.isfile() or member.isdir()): raise SystemExit('Unsafe archive member')
    archive.extractall(folder/'extracted',filter='data')
print(f'Verified update extracted to {folder}/extracted. Close your player and follow its README.')
