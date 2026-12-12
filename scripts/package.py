#!/usr/bin/env python3
"""Package only freshly built binaries. Paths in ZIPs are always POSIX."""
import argparse, hashlib, pathlib, shutil, tarfile, tempfile, zipfile
ROOT = pathlib.Path(__file__).resolve().parents[1]

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def pe_machine(path):
    data = path.read_bytes()
    assert data[:2] == b'MZ', path
    offset = int.from_bytes(data[60:64], 'little')
    assert data[offset:offset+4] == b'PE\0\0', path
    return int.from_bytes(data[offset+4:offset+6], 'little')

def elf_machine(path):
    data = path.read_bytes()
    assert data[:4] == b'\x7fELF' and data[4:6] == b'\x02\x01', path
    return int.from_bytes(data[18:20], 'little')

def copy(src, dst):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)

def common(folder):
    for name in ('LICENSE','THIRD-PARTY-NOTICES.md'):
        copy(ROOT/name,folder/name)

def package(binaries, output):
    output.mkdir(parents=True,exist_ok=True)
    produced=[]
    with tempfile.TemporaryDirectory() as temp:
        base=pathlib.Path(temp)
        for player,dll in [('mpv','cinema_glow.dll'),('vlc','libcinema_glow_plugin.dll')]:
            folder=base/f'cinema-glow-{player}-windows'; common(folder)
            requirement = ('The system installer requires VLC 3.0.23.' if player == 'vlc'
                           else 'Use a recent mpv build with C plugin support and gpu-next.')
            (folder/'README.md').write_text(f'# Cinema Glow for {player} on Windows\n\nClose the player and run Install Cinema Glow.cmd. Re-run with a newer package to update. Run Uninstall Cinema Glow.cmd to remove the plugin; shared settings are preserved. {requirement} For updates, run Update.ps1 with -Repository OWNER/REPO -Player {player}. See the source repository for settings and optional cleanup.\n')
            for name in ('Install.ps1','Update.ps1'):
                copy(ROOT/'installer'/name,folder/name)
            for verb in ('Install','Uninstall'):
                copy(ROOT/'installer'/f'{verb}-{player}.cmd',folder/f'{verb} Cinema Glow.cmd')
            if player=='mpv': copy(ROOT/'mpv/script-opts/cinema-glow.conf',folder/'cinema-glow.conf')
            if player=='vlc':
                copy(ROOT/'installer/Run-vlc.cmd',folder/'Run Cinema Glow.cmd')
                with (folder/'README.md').open('a') as readme:
                    readme.write('\nRun Cinema Glow.cmd launches a separate VLC session with the packaged plugin and requires no administrator access. The launcher targets the VLC 3.0 plugin interface and checks module discovery before opening VLC.\n')
            for arch,machine in [('x86',0x14c),('x64',0x8664)]:
                src=binaries/f'windows-{arch}'/dll
                if pe_machine(src)!=machine: raise ValueError(f'Wrong architecture: {src}')
                copy(src,folder/'payload'/arch/dll)
            for file in folder.glob('*.cmd'):
                file.write_bytes(file.read_text().replace('\n','\r\n').encode())
            path=output/(folder.name+'.zip')
            with zipfile.ZipFile(path,'w',zipfile.ZIP_DEFLATED) as archive:
                for f in sorted(folder.rglob('*')):
                    if f.is_file(): archive.write(f,f.relative_to(folder).as_posix())
            produced.append(path)
        for arch,machine in [('x86_64',62),('aarch64',183)]:
            src=binaries/f'linux-{arch}'
            if arch=='aarch64' and not src.exists(): continue
            folder=base/f'cinema-glow-linux-{arch}'; common(folder)
            for name in ('installer/install-mpv-unix.sh','installer/update-linux.py','mpv/script-opts/cinema-glow.conf','vlc/run-unix.sh'):
                copy(ROOT/name,folder/name)
            for name,dest in [('cinema_glow.so','mpv/cinema_glow.so'),('libcinema_glow_plugin.so','vlc/build/libcinema_glow_plugin.so')]:
                if elf_machine(src/name)!=machine: raise ValueError(f'Wrong architecture: {src/name}')
                copy(src/name,folder/dest)
            (folder/'README.md').write_text('Install mpv: sh installer/install-mpv-unix.sh --plugin "$PWD/mpv/cinema_glow.so"\nSet vo=gpu-next and border-background=color in mpv.conf.\nRun VLC: sh vlc/run-unix.sh /path/to/video.mp4\nUninstall mpv: sh installer/install-mpv-unix.sh --uninstall\nUse matching VLC 3.0.x libraries; rebuild from source if incompatible.\n')
            path=output/(folder.name+'.tar.gz')
            with tarfile.open(path,'w:gz') as archive: archive.add(folder,arcname=folder.name)
            produced.append(path)
    (output/'SHA256SUMS.txt').write_text(''.join(f'{sha(p)}  {p.name}\n' for p in sorted(produced)))
    return produced

if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--binaries',type=pathlib.Path,required=True); p.add_argument('--output',type=pathlib.Path,default=ROOT/'dist'); a=p.parse_args()
    for path in package(a.binaries,a.output): print(path)
