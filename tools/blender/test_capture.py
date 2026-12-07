# SPDX-License-Identifier: GPL-3.0-or-later
"""The capture tools' steps run after the gate walk's own sequence ends."""

import re
import unittest

from capture import FIRST_CAPTURE_STEP, NEXT_STEP, ROOT, continue_past_the_walk, instrument
from capture_athlete import (DEFORMATION, JOINT_VIEWS, VIEW_AIMS, capture_cases, refused_grabs,
                             selected_samples)

MAIN = (ROOT / 'qml/RowPlay/Main.qml').read_text(encoding='utf-8')
GATE = (ROOT / 'crates/rowplay-app/src/backend/gate.rs').read_text(encoding='utf-8')


def next_step_line(text):
    lines = [line for line in text.splitlines() if line.lstrip().startswith('var next = finished')]
    if len(lines) != 1:
        raise AssertionError(f'{len(lines)} next-step lines')
    return lines[0]


def steps(cases):
    return [int(re.match(r'\s*case (\d+):', case).group(1)) for case in cases]


class CaptureStepsTest(unittest.TestCase):
    def test_the_walk_ends_before_the_capture_steps(self):
        # Why the hook exists: Rust's sequence stops past the full walk's
        # last step, below the capture's first step.
        last = int(re.search(r'if next > (\d+) \{\s*return None;', GATE).group(1))
        self.assertLess(last, FIRST_CAPTURE_STEP - 1)
        self.assertEqual(next_step_line(MAIN), NEXT_STEP)

    def test_capture_steps_count_up_past_the_walk(self):
        line = next_step_line(continue_past_the_walk(MAIN))
        self.assertIn(f'finished >= {FIRST_CAPTURE_STEP - 1} ? finished + 1', line)
        self.assertIn('Settings.gateNextStep(finished)', line)

    def test_style_capture_is_instrumented_and_continues(self):
        text = instrument(MAIN)
        self.assertIn(f'root.gateStep = {FIRST_CAPTURE_STEP - 1}', text)
        self.assertIn(f'finished >= {FIRST_CAPTURE_STEP - 1} ? finished + 1', next_step_line(text))
        cases = [line for line in text.splitlines()
                 if re.match(r'\s*case \d+:', line) and steps([line])[0] >= FIRST_CAPTURE_STEP]
        numbers = steps(cases)
        self.assertEqual(numbers, list(range(FIRST_CAPTURE_STEP, FIRST_CAPTURE_STEP + len(numbers))))
        self.assertIn('Qt.quit()', cases[-1])

    def test_athlete_capture_steps_are_contiguous_and_end_the_walk(self):
        for selection in ('all', 'stressed', 'ski', 'plant-release', 'deformation', 'sweep'):
            cases, expected = capture_cases('light', 1, selection)
            numbers = steps(cases)
            self.assertEqual(numbers, list(range(FIRST_CAPTURE_STEP, FIRST_CAPTURE_STEP + len(numbers))))
            self.assertIn('Qt.quit()', cases[-1])
            self.assertTrue(expected)

    def test_the_deformation_selection_takes_every_joint_as_drawn_and_in_clay(self):
        samples, views = selected_samples('deformation')
        self.assertEqual([name for chosen in samples.values() for name, _ in chosen], list(DEFORMATION))
        _, expected = capture_cases('light', 1, 'deformation')
        for name in DEFORMATION:
            for view in JOINT_VIEWS:
                self.assertIn(view, VIEW_AIMS)
                self.assertIn(f'{name}-{view}', expected)
                self.assertIn(f'{name}-{view}-clay', expected)
            # The hand views show the wrists; their masks check the skinning.
            self.assertIn(f'{name}-left-mask', expected)
            self.assertIn(f'{name}-right-mask', expected)

    def test_the_sweep_covers_the_cycle_and_checks_one_silhouette_a_sport(self):
        samples, _ = selected_samples('sweep')
        for chosen in samples.values():
            self.assertEqual([step for _, step in chosen], list(range(0, 2000, 50)))
        _, expected = capture_cases('light', 1, 'sweep')
        self.assertEqual(sum(name.endswith('-chase') for name in expected), 120)
        self.assertEqual(sorted(name for name in expected if name.endswith('-mask')),
                         sorted(f'{sport}-sweep-0000-{hand}-mask'
                                for sport in ('row', 'ski', 'bike') for hand in ('left', 'right')))

    def test_only_a_refused_flat_grab_is_tolerated(self):
        mask = '[1.0] gate capture REFUSED ski-plant-left-mask: flat: one colour'
        clay = '[1.0] gate capture REFUSED ski-plant-hip-clay: flat: one colour'
        view = '[1.0] gate capture REFUSED ski-plant-left: flat: one colour'
        self.assertEqual(refused_grabs(0, 'gate capture ski-plant-left ok: opaque'), [])
        self.assertEqual(refused_grabs(3, mask), ['ski-plant-left-mask'])
        self.assertEqual(refused_grabs(3, clay), ['ski-plant-hip-clay'])
        for status, log in ((3, view), (3, ''), (0, mask), (1, ''), (-6, mask)):
            with self.assertRaises(ValueError):
                refused_grabs(status, log)
        # A mask or a clay view is excused for being flat, and for nothing else.
        for cause in ('fully transparent (alpha 0 in every sampled pixel)',
                      "shows the previous sport's frame: byte-identical to row-catch-hip-clay",
                      'could not be checked: its PPM could not be read'):
            for name in ('ski-plant-left-mask', 'ski-plant-hip-clay'):
                with self.assertRaises(ValueError):
                    refused_grabs(3, f'[1.0] gate capture REFUSED {name}: {cause}')
                with self.assertRaises(ValueError):
                    # ... also beside a grab that is excused.
                    refused_grabs(3, '\n'.join([mask, f'[1.1] gate capture REFUSED {name}: {cause}']))


if __name__ == '__main__':
    unittest.main()
