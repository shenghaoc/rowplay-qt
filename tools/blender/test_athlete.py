# SPDX-License-Identifier: GPL-3.0-or-later
"""Fault injection for the athlete's native evidence chain."""
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np

from export_athlete import ROOT, ROLES, read_glb
from capture_athlete import cargo_artifacts, material_parameters, validate_materials
from athlete_evidence import MAP_FIELDS, SCALAR_FIELDS
from athlete_skin import MASKS_SCHEMA, Glb, bone, helper, load_masks, skin_all, palm_reach_bound

ATHLETE = ROOT/'assets/replay/authored/rowplay-athlete'


def palms_by_weight(glb, contract):
    """Stand-in palm masks for tests that run without Blender: the vertices
    the hand bone moves most. `athlete_masks.py` reads the real ones from
    the source's face sets."""
    names = [glb.json['nodes'][i]['name'] for i in glb.json['skins'][0]['joints']]
    primitives = []
    for primitive in glb.json['meshes'][0]['primitives']:
        joints = glb.accessor(primitive['attributes']['JOINTS_0']).astype(int)
        weights = glb.accessor(primitive['attributes']['WEIGHTS_0'])
        top = joints[np.arange(len(joints)), np.argmax(weights, axis=1)]
        primitives.append({side+'Palm': [int(i) for i in np.flatnonzero(
            top == names.index(bone(contract, side.lower()+'Hand')))] for side in ('Left', 'Right')})
    return {'schema': MASKS_SCHEMA, 'regions': ['LeftPalm', 'RightPalm'], 'primitives': primitives}


class SkinTests(unittest.TestCase):
    def test_all_primitives_recover_bind_and_fit_conservative_reach_bound(self):
        glb = Glb(ATHLETE.with_suffix('.glb'))
        contract = json.loads(ATHLETE.with_suffix('.contract.json').read_text(encoding='utf-8'))
        masks = palms_by_weight(glb, contract)
        rig = Glb(ROOT/'assets/replay/rowplay-rigs-v3.glb')
        names = [glb.json['nodes'][i]['name'] for i in glb.json['skins'][0]['joints']]
        inverse = glb.accessor(glb.json['skins'][0]['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
        def basis(m):
            return [m[:3,3].tolist(), *[(m[:3,3]+m[:3,i]).tolist() for i in range(3)]]
        record = dict(nodes={n:basis(m) for n,m in zip(names,np.linalg.inv(inverse))},
                      rig=basis(np.eye(4)), name='bind-test', sport=2,
                      equipment={'equipment:bike:frame-assembly:brake-hoods':basis(np.eye(4))})
        posed,t,labelled,rest,weights,_ = skin_all(glb,masks,record)
        triangles = sum(glb.json['accessors'][p['indices']]['count']//3
                        for p in glb.json['meshes'][0]['primitives'])
        self.assertEqual(len(t),triangles)
        np.testing.assert_allclose(posed,rest,atol=2e-7)
        bounds = palm_reach_bound(glb,contract,masks,rig,record)
        for row in bounds:
            self.assertTrue(labelled[row['side']+'Palm'].any())
            measured = np.linalg.norm(posed[labelled[row['side']+'Palm']]-row['shoulder'],axis=1).max()
            self.assertLessEqual(measured,row['conservative_palm_skin_radius_m']+1e-7)


class ContractTests(unittest.TestCase):
    def test_roles_and_helpers_name_the_glb_joints(self):
        doc, _ = read_glb(ATHLETE.with_suffix('.glb'))
        contract = json.loads(ATHLETE.with_suffix('.contract.json').read_text(encoding='utf-8'))
        joints = {doc['nodes'][i]['name'] for i in doc['skins'][0]['joints']}
        for side in ('left', 'right'):
            self.assertIn(bone(contract, side+'Hand'), joints)
            self.assertIn(bone(contract, side+'UpperArm'), joints)
            for digit in ('index', 'middle', 'ring', 'pinky', 'thumb'):
                self.assertIn(helper(contract, side, digit, 'distal'), joints)
                self.assertGreater(contract['hands'][side]['tipLengths'][digit], 0)


class MaskTests(unittest.TestCase):
    def setUp(self):
        self.temp = TemporaryDirectory(); self.addCleanup(self.temp.cleanup)
        self.capture = Path(self.temp.name)
        self.record = {'schema': MASKS_SCHEMA, 'regions': [], 'primitives': [],
                       'blend': {'sha256': hashlib.sha256(ATHLETE.with_suffix('.blend').read_bytes()).hexdigest()},
                       'glb': {'sha256': hashlib.sha256(ATHLETE.with_suffix('.glb').read_bytes()).hexdigest()}}

    def write(self):
        (self.capture/'masks.json').write_text(json.dumps(self.record), encoding='utf-8', newline='\n')

    def test_masks_of_the_committed_files_are_read(self):
        self.write()
        self.assertEqual(load_masks(self.capture)['schema'], MASKS_SCHEMA)

    def test_missing_masks_are_refused(self):
        with self.assertRaisesRegex(ValueError, 'athlete_masks'): load_masks(self.capture)

    def test_masks_of_another_blend_are_refused(self):
        self.record['blend']['sha256'] = '0'*64
        self.write()
        with self.assertRaisesRegex(ValueError, 'another .blend'): load_masks(self.capture)

    def test_masks_of_another_glb_are_refused(self):
        self.record['glb']['sha256'] = '0'*64
        self.write()
        with self.assertRaisesRegex(ValueError, 'another .glb'): load_masks(self.capture)


class CargoTests(unittest.TestCase):
    def setUp(self):
        self.temp = TemporaryDirectory(); self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        out = self.root/'out'; (out/'replay-balsam/athlete/meshes').mkdir(parents=True)
        (self.root/'app').write_text('current executable', encoding='utf-8', newline='\n')
        (out/'replay-balsam/athlete/meshes/rowplayAthlete_mesh.mesh').write_bytes(b'current mesh')
        (out/'replay_athlete.json').write_text('{}', encoding='utf-8', newline='\n')
        (out/'replay-balsam/athlete/Rowplay_athlete.qml').write_text(
            'objectName: "rowplayAthlete"\n'+'required property color x\n'*8, encoding='utf-8', newline='\n')
        self.target = {'kind': ['bin'], 'name': 'rowplay-app'}
        self.messages = [dict(reason='compiler-artifact', package_id='current',
                              target=self.target, executable='app'),
                         dict(reason='build-script-executed', package_id='current', out_dir='out')]

    def select(self):
        return cargo_artifacts(self.messages, 'current', self.target, self.root)

    def test_only_this_invocation_is_selected(self):
        self.messages.append(dict(reason='build-script-executed', package_id='stale', out_dir='missing'))
        self.assertEqual(self.select()['executable'], str(self.root/'app'))

    def test_no_fallback_to_existing_output(self):
        self.messages.pop()
        with self.assertRaisesRegex(ValueError, 'exactly one'): self.select()

    def test_ambiguous_current_output(self):
        self.messages.append(self.messages[-1].copy())
        with self.assertRaisesRegex(ValueError, 'exactly one'): self.select()

    def test_wrong_target(self):
        self.messages[0]['target'] = {'kind': ['test'], 'name': 'rowplay-app'}
        with self.assertRaisesRegex(ValueError, 'exactly one'): self.select()

    def test_missing_static_role(self):
        (self.root/'out/replay-balsam/athlete/Rowplay_athlete.qml').write_text('old athlete', encoding='utf-8', newline='\n')
        with self.assertRaisesRegex(ValueError, 'static athlete'): self.select()

    def test_missing_mesh_does_not_fall_back(self):
        (self.root/'out/replay-balsam/athlete/meshes/rowplayAthlete_mesh.mesh').unlink()
        with self.assertRaisesRegex(ValueError, 'mesh inventory'): self.select()

    def test_second_mesh_is_refused(self):
        (self.root/'out/replay-balsam/athlete/meshes/other_mesh.mesh').write_bytes(b'other')
        with self.assertRaisesRegex(ValueError, 'mesh inventory'): self.select()


class MaterialTests(unittest.TestCase):
    def setUp(self):
        self.expected = material_parameters(read_glb(ATHLETE.with_suffix('.glb'))[0])
        materials = []
        for role in ROLES:
            state = dict.fromkeys(SCALAR_FIELDS, 0)
            state.update(dict.fromkeys(MAP_FIELDS, None))
            state.update(self.expected[role])
            state.update(vertexColorsEnabled=True, alphaMode=3, opacity=1, cullMode=0, emissiveFactor=[0,0,0])
            materials.append(dict(objectName=role, identity=role, state=state))
        self.record = dict(name='row-catch-upper', schemeDark=False, tier=1,
                           enums={'opaque':3, 'back':0}, materials=[dict(
                               objectName='rowplayAthlete', materialCount=8, materials=materials)])

    def validate(self):
        return validate_materials([self.record], self.expected, 'light', 1)

    def test_eight_source_roles(self):
        self.assertTrue(self.validate()['productionMaterialStateVerified'])

    def test_texture_injection(self):
        self.record['materials'][0]['materials'][0]['state']['normalMap'] = {'source':'unapproved'}
        with self.assertRaisesRegex(ValueError, 'texture'): self.validate()

    def test_shared_material_object(self):
        self.record['materials'][0]['materials'][1]['identity'] = ROLES[0]
        with self.assertRaisesRegex(ValueError, 'share'): self.validate()

    def test_source_roughness_drift(self):
        self.record['materials'][0]['materials'][2]['state']['roughness'] = .1
        with self.assertRaisesRegex(ValueError, 'roughness'): self.validate()

    def test_wrong_scheme(self):
        self.record['schemeDark'] = True
        with self.assertRaisesRegex(ValueError, 'scheme'): self.validate()


if __name__ == '__main__':
    unittest.main()
