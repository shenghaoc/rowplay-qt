# SPDX-License-Identifier: GPL-3.0-or-later
"""Fault injection for the athlete's native evidence chain."""
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np

from export_athlete import (ROOT, ROLES, DIGITS, FLESH_RANGE, FLESH_STATIONS, SIDES, ContractError,
                            first_exit, read_glb, validate_flesh)
from capture_athlete import cargo_artifacts, material_parameters, validate_materials
from athlete_evidence import MAP_FIELDS, SCALAR_FIELDS
from athlete_record import REPOSITORY, manifest_lines, portable, prepare_record, skin_rows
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


class DigitFleshTests(unittest.TestCase):
    """The digit flesh the export measures (`export_athlete.digit_flesh`)."""

    def setUp(self):
        contract = json.loads(ATHLETE.with_suffix('.contract.json').read_text(encoding='utf-8'))
        self.flesh = {side: contract['hands'][side]['digitFlesh'] for side in SIDES}

    def test_the_committed_contract_carries_every_station(self):
        validate_flesh(self.flesh)
        for side in SIDES:
            for digit in DIGITS:
                for station in FLESH_STATIONS:
                    value = self.flesh[side][digit][station]
                    # Truncated to the micrometre, as the export writes it.
                    self.assertEqual(value, int(round(value * 1e6)) / 1e6)

    def test_the_two_hands_are_measured_alike(self):
        # The hands are mirror images in the source; their flesh differs by
        # 0.24 mm at most (the ring finger's pad). A ray that missed its
        # digit on one side would differ by millimetres.
        for digit in DIGITS:
            for station in FLESH_STATIONS:
                left, right = (self.flesh[side][digit][station] for side in SIDES)
                self.assertLess(abs(left - right), 0.0005, f'{digit} {station}')

    def refused(self, edit):
        flesh = json.loads(json.dumps(self.flesh))
        edit(flesh)
        with self.assertRaisesRegex(ContractError, 'digit flesh'):
            validate_flesh(flesh)

    def test_flesh_outside_the_range_is_refused(self):
        low, high = FLESH_RANGE
        for value in (low / 2, high * 2, -0.01, float('nan'), float('inf')):
            self.refused(lambda f: f['left']['ring'].__setitem__('pad', value))

    def test_a_missing_or_extra_station_is_refused(self):
        self.refused(lambda f: f['right']['thumb'].pop('distal'))
        self.refused(lambda f: f['right']['index'].__setitem__('proximal', 0.01))

    def test_a_missing_digit_or_hand_is_refused(self):
        self.refused(lambda f: f['left'].pop('pinky'))
        self.refused(lambda f: f.pop('right'))

    def test_a_value_that_is_not_a_number_is_refused(self):
        self.refused(lambda f: f['left']['middle'].__setitem__('intermediate', '0.01'))
        self.refused(lambda f: f['left']['middle'].__setitem__('intermediate', None))


class FirstExitTests(unittest.TestCase):
    """The ray cast the flesh is measured with, on a closed cube 2 m wide
    centred at the origin, its faces wound outward."""

    def setUp(self):
        self.points = np.array([[x, y, z] for x in (-1.0, 1.0) for y in (-1.0, 1.0) for z in (-1.0, 1.0)])
        quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
        self.triangles = np.array([t for a, b, c, d in quads for t in ((a, b, c), (a, c, d))])
        centre = self.points[self.triangles].mean(axis=1)
        normals = np.cross(self.points[self.triangles[:, 1]] - self.points[self.triangles[:, 0]],
                           self.points[self.triangles[:, 2]] - self.points[self.triangles[:, 0]])
        self.assertTrue(((normals * centre).sum(axis=1) > 0).all(), 'the cube is wound outward')

    def test_a_ray_from_inside_reports_the_distance_to_the_skin(self):
        distance = first_exit(np.array([0.25, 0.0, 0.0]), np.array([0.0, 0.0, -1.0]),
                              self.points, self.triangles)
        self.assertAlmostEqual(distance, 1.0, places=12)
        distance = first_exit(np.array([0.25, 0.5, 0.0]), np.array([1.0, 0.0, 0.0]),
                              self.points, self.triangles)
        self.assertAlmostEqual(distance, 0.75, places=12)

    def test_a_ray_from_outside_is_refused(self):
        # It enters the cube first: its origin is not inside the skin.
        self.assertIsNone(first_exit(np.array([0.0, 0.0, 3.0]), np.array([0.0, 0.0, -1.0]),
                                     self.points, self.triangles))

    def test_a_ray_that_misses_is_refused(self):
        self.assertIsNone(first_exit(np.array([0.0, 0.0, 3.0]), np.array([0.0, 0.0, 1.0]),
                                     self.points, self.triangles))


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


class RecordTests(unittest.TestCase):
    def test_manifest_names_no_machine_directory(self):
        """This OS's own paths, separators included, come out the same everywhere."""
        package = 'path+' + (REPOSITORY / 'crates/rowplay-app').as_uri() + '#0.1.0'
        manifest = {'cargo': {'executable': str(REPOSITORY / 'target/debug/rowplay-app'),
                              'cache': str(Path.home() / '.cache/qt'), 'package_id': package},
                    'qt': '6.11.3'}
        self.assertEqual(portable(manifest)['cargo'],
                         {'executable': './target/debug/rowplay-app', 'cache': '~/.cache/qt',
                          'package_id': 'path+file://./crates/rowplay-app#0.1.0'})

    def test_a_root_is_replaced_only_where_a_directory_name_ends(self):
        roots = ((Path('/home/alice/rowplay-qt'), '.'), (Path('/home/alice'), '~'))
        manifest = {'executable': '/home/alice/rowplay-qt-target/debug/rowplay-app',
                    'out_dir': '/home/alice/rowplay-qt/target/debug/build',
                    'checkout': '/home/alice/rowplay-qt', 'home': '/home/alice',
                    'other': '/home/alicex/rowplay-qt',
                    'package_id': 'path+file:///home/alice/rowplay-qt/crates/rowplay-app#0.1.0'}
        self.assertEqual(portable(manifest, roots),
                         {'executable': '~/rowplay-qt-target/debug/rowplay-app',
                          'out_dir': './target/debug/build', 'checkout': '.', 'home': '~',
                          'other': '/home/alicex/rowplay-qt',
                          'package_id': 'path+file://./crates/rowplay-app#0.1.0'})

    def test_a_record_holds_one_capture(self):
        with TemporaryDirectory() as temp:
            record = Path(temp)/'light'
            prepare_record(record)
            self.assertEqual(list(record.iterdir()), [])
            for name in ('row-panel.jpg', 'bike-panel.jpg', 'skin.csv', 'manifest.json'):
                (record/name).write_text('an earlier capture', encoding='utf-8', newline='\n')
            prepare_record(record)
            self.assertEqual(list(record.iterdir()), [], 'an earlier run\'s files are removed')
            (record/'skin.csv').write_text('an earlier capture', encoding='utf-8', newline='\n')
            (record/'notes.md').write_text('not generated', encoding='utf-8', newline='\n')
            with self.assertRaisesRegex(ValueError, 'notes.md is not part of a generated record'):
                prepare_record(record)
            self.assertTrue((record/'skin.csv').is_file(), 'a refused directory is left as it was')

    def test_manifest_is_one_key_per_line(self):
        manifest = {'schema': 'rowplay.athlete.native.v1', 'samples': {'1001': [['row-catch', 0]]}}
        text = manifest_lines(manifest)
        self.assertEqual(json.loads(text), manifest)
        self.assertEqual(len(text.splitlines()), len(manifest) + 2)

    def test_skin_rows_fill_each_regions_own_columns(self):
        region = dict(triangles=10, actual_min_mm=0.0004, actual_p05_mm=1.25,
                      actual_fraction_within_2mm=0.5, proxy_min_signed_mm=-2.0,
                      proxy_penetration_fraction=0.125)
        thumb = dict(region, terminal_to_own_skin_mm=0.25, terminal_to_equipment_mm=30.0)
        rows = list(skin_rows([{'name': 'row-catch-chase', 'hands': {'Left': {
            'palm_landmark_to_palm_skin_mm': 0.5, 'palm_landmark_to_equipment_mm': 1.875,
            'regions': {'Palm': region, 'Thumb': thumb}}}}]))
        common = [10, '0.000', '1.250', '0.5000', '-2.000', '0.1250']
        self.assertEqual(rows, [['row-catch', 'Left', 'Palm', *common, '', '', '0.500', '1.875'],
                                ['row-catch', 'Left', 'Thumb', *common, '0.250', '30.000', '', '']])


if __name__ == '__main__':
    unittest.main()
