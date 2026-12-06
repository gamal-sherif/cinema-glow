import importlib.util, pathlib, tempfile, unittest, zipfile, tarfile, hashlib
spec=importlib.util.spec_from_file_location('package', pathlib.Path(__file__).resolve().parents[1]/'scripts/package.py')
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
class PackageTests(unittest.TestCase):
    def test_archives_and_checksums(self):
        # Synthetic headers are only packaging test fixtures, never release binaries.
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d); bins=root/'bins'
            for arch,machine in [('x86',0x14c),('x64',0x8664)]:
                folder=bins/f'windows-{arch}'; folder.mkdir(parents=True)
                data=bytearray(70); data[:2]=b'MZ'; data[60:64]=(64).to_bytes(4,'little'); data[64:68]=b'PE\0\0'; data[68:70]=machine.to_bytes(2,'little')
                for name in ['cinema_glow.dll','libcinema_glow_plugin.dll']: (folder/name).write_bytes(data)
            folder=bins/'linux-x86_64'; folder.mkdir(); data=bytearray(64); data[:6]=b'\x7fELF\x02\x01'; data[18:20]=(62).to_bytes(2,'little')
            for name in ['cinema_glow.so','libcinema_glow_plugin.so']: (folder/name).write_bytes(data)
            output=root/'dist'; archives=p.package(bins,output); self.assertEqual(len(archives),3)
            for path in archives:
                self.assertIn(hashlib.sha256(path.read_bytes()).hexdigest(),(output/'SHA256SUMS.txt').read_text())
                if path.suffix=='.zip':
                    with zipfile.ZipFile(path) as z:
                        self.assertIsNone(z.testzip()); self.assertTrue(all('\\' not in n for n in z.namelist())); self.assertIn('Uninstall Cinema Glow.cmd',z.namelist())
                else:
                    with tarfile.open(path) as t: self.assertTrue(any(n.endswith('/mpv/cinema_glow.so') for n in t.getnames()))
            (bins/'windows-x86/cinema_glow.dll').write_bytes((bins/'windows-x64/cinema_glow.dll').read_bytes())
            with self.assertRaises(ValueError): p.package(bins,root/'wrong')
if __name__=='__main__': unittest.main()
