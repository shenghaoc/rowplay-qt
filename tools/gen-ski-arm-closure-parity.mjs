// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * Generate the SkiErg arm-closure parity fixture (issue #44).
 *
 * One command, from the repository root (needs `pnpm install` in
 * reference/rowplay first, Node >= 23.6):
 *
 *   node --experimental-transform-types tools/gen-ski-arm-closure-parity.mjs
 *
 * `replay-v4-hand-parity.json` records the web's rendered hand as per-step
 * deltas. Deltas cannot see a position that is wrong by the same amount on
 * every step, nor one that drifts slowly with the phase — the pelvis target
 * of issue #44 was exactly that kind of defect (a phase-varying sagittal
 * translation of the whole chain, up to 7.7 cm). This fixture records the
 * same sweep's ABSOLUTE positions at a subsample of steps, in the avatar
 * group's frame (the port's rig-root space): the pelvis the V4 `prepare`
 * lands, each posed shoulder `refineV4Targets` samples, what `placePoleArms`
 * hands the V4 chain (the hand target's position and orientation, the elbow
 * marker, the pole's snow contact), and what the chain then renders (hand
 * bone, its orientation, the elbow and the grip-channel contact point).
 *
 * Instrument shape (AGENTS.md): the real `ReplayV4MotionController` on the
 * real SkiErg avatar, wired as `gen-v4-hand-parity.mjs` wires it (the
 * production effector offsets, without the production `gripContract`, which
 * moves no recorded position and the hand frame by under 1e-4 rad — tracked
 * in issue #190), driven the way the dense
 * guard drives the port (`fallbackStrokePose("skierg", phase, 30)`,
 * `meters = step · 3`) in `renderer3d.ts`'s order, reading transforms out of
 * the scene graph. It reproduces nothing about the port.
 */
import { register } from "node:module";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

register("./gen-rig-phase-resolve.mjs", import.meta.url);

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");
const REFERENCE = join(REPO, "reference", "rowplay");
const REPLAY = join(REFERENCE, "src", "lib", "replay");
const OUT_DEFAULT = join(REPO, "tests", "fixtures", "replay-ski-arm-closure-parity.json");

/** The reference commit this generator is pinned to (docs/source-map.md). */
const PINNED_COMMIT = "173c6facbcedef419ad39168c5e3e642abb7e57e";
const GENERATOR_VERSION = "gen-ski-arm-closure-parity/1.0.0";

/** The web sources whose evaluation this fixture captures. */
const SOURCE_FILES = [
  "renderer3dSkiAvatar.ts",
  "renderer3dV4Motion.ts",
  "renderer3dV4Assets.ts",
  "renderer3dAvatarKit.ts",
  "figurePose.ts",
  "handGrip.ts",
  "skiGripReach.ts",
  "strokeModel.ts",
  "motionGraph.ts",
  "motion.ts",
  "skiEquipment.ts",
];

/** The dense guard's sweep: density, stroke rate and distance advance. */
const STEPS = 2000;
const RATE_SPM = 30;
const METERS_PER_STEP = 3.0;
/**
 * Recorded steps: every eighth step of the sweep, plus every step around the
 * two wrist-refinement ±π snaps (window 1 at step 522, window 2 at 1399),
 * where a closure that lands on the wrong branch shows first.
 */
const STRIDE = 8;
const DENSE_WINDOWS = [
  [516, 536],
  [1393, 1406],
];
const AVATAR_ARGS = {
  accent: 0x3b82f6,
  castShadow: false,
  opacity: 1,
  bodySegments: 16,
  quality: "high",
};

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function gitHead() {
  return execFileSync("git", ["-C", REFERENCE, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
}

// Tracked files of the reference checkout that differ from its HEAD. The pin
// check alone would let a locally edited source or GLB be evaluated while the
// fixture names the clean commit. Untracked and ignored files (node_modules)
// are outside the pin either way.
function gitModified() {
  return execFileSync(
    "git",
    ["-C", REFERENCE, "status", "--porcelain", "--untracked-files=no"],
    { encoding: "utf8" },
  ).trim();
}

function stableStringify(value, { indent = 1 } = {}) {
  const PLACEHOLDER = "__STABLE_NUMBER__";
  const numbers = [];
  const replacer = (_key, v) => {
    if (typeof v === "number") {
      if (!Number.isFinite(v)) throw new Error(`non-finite number ${v}`);
      const literal =
        Number.isInteger(v) && Object.is(v, Math.trunc(v)) && Math.abs(v) < 1e17
          ? v.toString()
          : v.toPrecision(17);
      numbers.push(literal);
      return PLACEHOLDER;
    }
    return v;
  };
  const rendered = JSON.stringify(value, replacer, indent);
  let cursor = 0;
  return rendered.replace(new RegExp(`"${PLACEHOLDER}"`, "g"), () => numbers[cursor++]);
}

function recorded(step) {
  return step % STRIDE === 0 || DENSE_WINDOWS.some(([lo, hi]) => step >= lo && step < hi);
}

async function main() {
  const out = process.argv[2] ? resolve(process.argv[2]) : OUT_DEFAULT;
  const head = gitHead();
  if (head !== PINNED_COMMIT) {
    console.error(
      `reference/rowplay is at ${head}, expected the pinned ${PINNED_COMMIT}.\n` +
        `Check out the pinned commit (docs/source-map.md) or update the pin in this script.`,
    );
    return 1;
  }
  const modified = gitModified();
  if (modified) {
    console.error(
      `reference/rowplay has local changes to tracked files, so the output would not be ` +
        `the pinned commit's:\n${modified}\nRestore them (git -C reference/rowplay ` +
        `restore .) and run again.`,
    );
    return 1;
  }
  const sourceFileSha256s = {};
  for (const file of SOURCE_FILES) {
    sourceFileSha256s[file] = sha256(await readFile(join(REPLAY, file)));
  }

  const url = (file) => pathToFileURL(join(REPLAY, file)).href;
  const THREE = await import("three");
  const { makeSkierAvatar } = await import(url("renderer3dSkiAvatar.ts"));
  const { installReplayV4MotionController } = await import(url("renderer3dV4Motion.ts"));
  const { fetchReplayV4Asset, tryCreateReplayV4AthleteInstance } = await import(
    url("renderer3dV4Assets.ts")
  );
  const { fallbackStrokePose } = await import(url("strokeModel.ts"));
  const { HAND_FIST_CENTRE } = await import(url("handGrip.ts"));
  const { SKI_ATHLETE_PROPORTIONS } = await import(url("skiEquipment.ts"));

  // The production asset load (renderer3dLoader.ts → loadReplayV4Asset).
  const glb = await readFile(join(REFERENCE, "static", "replay-assets", "rowplay-athlete-v4.glb"));
  const template = await fetchReplayV4Asset(
    async () =>
      new Response(new Uint8Array(glb.buffer, glb.byteOffset, glb.byteLength), { status: 200 }),
  );

  // Wired as `gen-v4-hand-parity.mjs` (no `gripContract`; issue #190).
  const avatar = makeSkierAvatar(
    AVATAR_ARGS.accent,
    AVATAR_ARGS.castShadow,
    AVATAR_ARGS.opacity,
    AVATAR_ARGS.bodySegments,
    AVATAR_ARGS.quality,
  );
  const scene = new THREE.Scene();
  scene.add(avatar.group);
  const instance = tryCreateReplayV4AthleteInstance(template);
  const motion = installReplayV4MotionController({
    sport: "skierg",
    parent: avatar.group,
    fallbackRoot: avatar.group,
    instance,
    targets: avatar.v4Targets,
    quality: AVATAR_ARGS.quality,
    castShadow: AVATAR_ARGS.castShadow,
    receiveShadow: false,
    effectorOffsets: {
      leftHand: { x: -HAND_FIST_CENTRE.x, y: HAND_FIST_CENTRE.y, z: HAND_FIST_CENTRE.z },
      rightHand: { x: HAND_FIST_CENTRE.x, y: HAND_FIST_CENTRE.y, z: HAND_FIST_CENTRE.z },
    },
  });
  if (!motion) throw new Error("no V4 controller");
  if (motion.root.parent !== avatar.group) throw new Error("V4 root is not on the avatar");

  const sides = [
    {
      name: "left",
      sign: -1,
      hand: "v4LeftHand",
      forearm: "v4LeftForearm",
      upperArm: "v4LeftUpperArm",
      handTarget: "leftHand",
      elbowTarget: "leftElbow",
      tip: "skierg-pole-contact-left",
    },
    {
      name: "right",
      sign: 1,
      hand: "v4RightHand",
      forearm: "v4RightForearm",
      upperArm: "v4RightUpperArm",
      handTarget: "rightHand",
      elbowTarget: "rightElbow",
      tip: "skierg-pole-contact-right",
    },
  ];
  for (const side of sides) {
    for (const bone of [side.hand, side.forearm, side.upperArm]) {
      if (!instance.bones[bone]) throw new Error(`missing bone ${bone}`);
    }
    if (!avatar.group.getObjectByName(side.tip)) throw new Error(`missing ${side.tip}`);
  }

  // Everything is read in the avatar group's frame: the port's rig-root space.
  const groupInverse = new THREE.Quaternion();
  const local = (point) => {
    const p = point.clone();
    avatar.group.worldToLocal(p);
    return [p.x, p.y, p.z];
  };
  const position = (object) => local(object.getWorldPosition(new THREE.Vector3()));
  const orientation = (object) => {
    avatar.group.getWorldQuaternion(groupInverse).invert();
    const q = object.getWorldQuaternion(new THREE.Quaternion()).premultiply(groupInverse);
    return [q.x, q.y, q.z, q.w];
  };
  const distance = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

  const samples = [];
  let worstResidual = 0;
  let worstRootDrift = 0;
  let worstPoleLength = 0;
  for (let step = 0; step < STEPS; step++) {
    const cycle = step / STEPS;
    const pose = fallbackStrokePose("skierg", cycle * Math.PI * 2, RATE_SPM);
    avatar.animate(pose.phase, false, pose, step * METERS_PER_STEP);
    scene.updateMatrixWorld(true);
    // `renderer3d.ts`'s drive order, verbatim: prepare → refineV4Targets →
    // resolveWorldContacts → constrain.
    if (!motion.prepare(pose)) {
      throw new Error(`prepare failed at ${step}: ${motion.root.userData.replayV4Failure}`);
    }
    scene.updateMatrixWorld(true);
    const pelvis = position(instance.bones.v4Hips);
    const shoulders = Object.fromEntries(
      sides.map((side) => [side.name, local(motion.getShoulderWorld(side.name))]),
    );
    const reaches = Object.fromEntries(
      sides.map((side) => [side.name, motion.getArmReach(side.name)]),
    );
    avatar.refineV4Targets?.(motion);
    scene.updateMatrixWorld(true);
    avatar.resolveWorldContacts?.();
    scene.updateMatrixWorld(true);
    const handed = {};
    for (const side of sides) {
      handed[side.name] = {
        handTarget: position(avatar.v4Targets[side.handTarget]),
        handTargetOrientation: orientation(avatar.v4Targets[side.handTarget]),
        elbowTarget: position(avatar.v4Targets[side.elbowTarget]),
        poleTip: position(avatar.group.getObjectByName(side.tip)),
      };
    }
    if (!motion.constrain()) {
      throw new Error(`constrain failed at ${step}: ${motion.root.userData.replayV4Failure}`);
    }
    scene.updateMatrixWorld(true);
    if (!recorded(step)) continue;

    const row = { step, cycle, pelvis };
    for (const side of sides) {
      const bone = instance.bones[side.hand];
      const contact = new THREE.Vector3(
        side.sign * HAND_FIST_CENTRE.x,
        HAND_FIST_CENTRE.y,
        HAND_FIST_CENTRE.z,
      );
      bone.localToWorld(contact);
      const entry = {
        shoulder: shoulders[side.name],
        armReach: reaches[side.name],
        ...handed[side.name],
        hand: position(bone),
        handOrientation: orientation(bone),
        elbow: position(instance.bones[side.forearm]),
        contact: local(contact),
      };
      worstResidual = Math.max(worstResidual, distance(entry.contact, entry.handTarget));
      worstRootDrift = Math.max(
        worstRootDrift,
        distance(entry.shoulder, position(instance.bones[side.upperArm])),
      );
      worstPoleLength = Math.max(
        worstPoleLength,
        Math.abs(distance(entry.handTarget, entry.poleTip) - SKI_ATHLETE_PROPORTIONS.poleLength),
      );
      row[side.name] = entry;
    }
    samples.push(row);
  }

  // Self-checks: refuse to write a fixture whose instrument is suspect. The
  // chain must close on the target it was handed; the shoulder the closure
  // was solved from must be the chain root the arm then hangs from (the
  // contact pass never moves it); and the pole must stay rigid.
  if (!(worstResidual < 1e-6)) {
    throw new Error(
      `contact self-check failed: worst |contact − hand target| = ${worstResidual}; ` +
        "do not write the fixture",
    );
  }
  if (!(worstRootDrift < 1e-9)) {
    throw new Error(
      `shoulder self-check failed: the sampled shoulder and the posed upper arm differ by ` +
        `${worstRootDrift}; do not write the fixture`,
    );
  }
  if (!(worstPoleLength < 1e-9)) {
    throw new Error(
      `pole self-check failed: |hand target − tip| strays ${worstPoleLength} from the pole ` +
        "length; do not write the fixture",
    );
  }

  const fixture = {
    schema: "rowplay-qt.replay-ski-arm-closure-parity.v1",
    description:
      "Absolute SkiErg arm-closure positions the web renders through the dense guard's " +
      "sweep (issue #44), in the avatar group's frame: the prepared pelvis, each sampled " +
      "shoulder and arm reach, what placePoleArms hands the V4 chain (hand target and its " +
      "orientation, elbow marker, pole tip) and what the chain renders (hand, its " +
      "orientation, elbow, grip-channel contact). Regenerate with " +
      "tools/gen-ski-arm-closure-parity.mjs.",
    sourceCommit: PINNED_COMMIT,
    generatorVersion: GENERATOR_VERSION,
    sourceFileSha256s,
    avatarArgs: AVATAR_ARGS,
    sport: "skierg",
    steps: STEPS,
    rateSpm: RATE_SPM,
    metersPerStep: METERS_PER_STEP,
    stride: STRIDE,
    denseWindows: DENSE_WINDOWS,
    sampleCount: samples.length,
    samples,
  };
  await writeFile(out, stableStringify(fixture) + "\n");
  console.log(
    `wrote ${out} (${samples.length} steps, worst residual ${worstResidual.toExponential(2)}, ` +
      `shoulder drift ${worstRootDrift.toExponential(2)}, pole length ${worstPoleLength.toExponential(2)}, ` +
      `${Object.keys(sourceFileSha256s).length} hashed sources)`,
  );
  return 0;
}

process.exit(await main());
