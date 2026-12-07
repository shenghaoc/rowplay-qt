# SPDX-License-Identifier: GPL-3.0-or-later
"""Fault-injection tests for the athlete evidence chain (no real checkout edits)."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from athlete_evidence import sha, verify_capture, verify_instrument


def git(repo,*args):
    return subprocess.check_output(['git','-C',str(repo),*args],stderr=subprocess.PIPE).decode().strip()


def commit(repo,message):
    git(repo,'add','--all')
    git(repo,'-c','user.name=Evidence Test','-c','user.email=evidence@example.invalid','commit','-qm',message)
    return git(repo,'rev-parse','HEAD')


class InstrumentHistoryTests(unittest.TestCase):
    def setUp(self):
        self.temp=TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);git(self.root,'init','-q')
        self.path='capture.py';(self.root/self.path).write_text('instrument\n', encoding='utf-8', newline='\n')
        self.pin=commit(self.root,'tooling')
        self.record={'commit':self.pin,'instruments':{self.path:sha(b'instrument\n')}}
        (self.root/'evidence').write_text('captured', encoding='utf-8', newline='\n');commit(self.root,'evidence')

    def verify(self): return verify_instrument(self.record,[self.path],self.root)
    def test_exact_ancestor_match(self): self.assertEqual(self.verify(),self.record)
    def test_wrong_recorded_hash(self):
        self.record['instruments'][self.path]='wrong'
        with self.assertRaisesRegex(ValueError,'different instrument; regenerate'): self.verify()
    def test_working_instrument_changed(self):
        (self.root/self.path).write_text('changed', encoding='utf-8', newline='\n')
        with self.assertRaisesRegex(ValueError,'different instrument; regenerate'): self.verify()
    def test_reviewed_committed_instrument_changed(self):
        (self.root/self.path).write_text('changed', encoding='utf-8', newline='\n');commit(self.root,'changed instrument')
        with self.assertRaisesRegex(ValueError,'different instrument; regenerate'): self.verify()
    def test_nonancestor_refused(self):
        head=git(self.root,'rev-parse','HEAD')
        git(self.root,'checkout','--orphan','unrelated');git(self.root,'rm','-rf','.')
        (self.root/'other').write_text('unrelated', encoding='utf-8', newline='\n');other=commit(self.root,'unrelated')
        git(self.root,'checkout','--detach',head);self.record['commit']=other
        with self.assertRaisesRegex(ValueError,'not an ancestor'): self.verify()


class CaptureInventoryTests(unittest.TestCase):
    """Analysis checks the capture's whole inventory, not the one the manifest lists."""
    def setUp(self):
        self.temp=TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);git(self.root,'init','-q')
        self.instruments=['capture.py','skin.py'];self.inputs=['athlete.glb','scene.qml']
        for name in self.instruments+self.inputs: (self.root/name).write_text(name+'\n', encoding='utf-8', newline='\n')
        pin=commit(self.root,'tooling')
        self.manifest={'tooling':{'commit':pin,'instruments':{
                           name:sha((name+'\n').encode()) for name in self.instruments}},
                       'inputs':{name:sha((name+'\n').encode()) for name in self.inputs}}

    def verify(self): return verify_capture(self.manifest,self.instruments,self.inputs,self.root)
    def test_complete_inventory_passes(self): self.assertEqual(self.verify(),self.manifest)
    def test_pruned_instrument_refused_before_its_bytes(self):
        del self.manifest['tooling']['instruments']['skin.py']
        (self.root/'skin.py').write_text('changed', encoding='utf-8', newline='\n')
        with self.assertRaisesRegex(ValueError,'instrument inventory differs'): self.verify()
    def test_pruned_input_refused_before_its_bytes(self):
        del self.manifest['inputs']['scene.qml']
        (self.root/'scene.qml').write_text('changed', encoding='utf-8', newline='\n')
        with self.assertRaisesRegex(ValueError,'input inventory differs'): self.verify()
    def test_input_drift_refused(self):
        (self.root/'athlete.glb').write_text('changed', encoding='utf-8', newline='\n')
        with self.assertRaisesRegex(ValueError,'input drift: athlete.glb'): self.verify()


if __name__=='__main__': unittest.main()
