// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * Generate the RowErg athlete oar-yaw parity fixture (issue #163).
 *
 * One command, from the repository root (needs `pnpm install` in
 * reference/rowplay first; generated on Node 22.23.5):
 *
 *   node --experimental-transform-types tools/gen-athlete-oar-parity.mjs
 *
 * `replay-rig-phase-parity.json` records the web's procedural RowErg rig:
 * there the oar solve starts from the torso-placed `rower-shoulder-*` node.
 * The web renders the replay with the authored athlete instead, and for it
 * `placeArms` (renderer3dRowAvatar.ts) takes a second path: `refineV4Targets`
 * samples the skinned skeleton's shoulders, wrist→palm contact offsets and arm
 * reach (`sampleV4ArmRefinement`), solves the rigid oar from the reach origin
 * `shoulder + contactOffset`, settles the arms onto that grip, measures how far
 * the settled wrist overshoots its structural reach (`reachCorrections`) and
 * solves a second time. The port poses the same athlete, so this is the path
 * its composed yaw (`Posed::oar_yaw`) has to match, and nothing recorded it.
 *
 * Instrument (AGENTS.md: "a generator that builds the web's real object and
 * samples its animated output records independent observables"): the real
 * RowErg avatar and the real athlete controller, wired as `renderer3d.ts`
 * wires them for a RowErg lane (its own `gripEffectorOffsets`,
 * `gripContractFor` and `replayV4ArmContactReach`, evaluated from that file),
 * driven in the renderer's order: `animate` → `prepare` →
 * `orientHandsToTargets` → `refineV4Targets` → `resolveWorldContacts` →
 * `constrain`. The rendered yaw is read from the oar node after the frame.
 *
 * The solve's inputs live in `placeArms`' closure. The generator observes
 * them through a recording proxy around the controller handed to
 * `refineV4Targets`: every controller call is logged with its returned value,
 * so the shoulders, contact offsets and arm reaches are the values the web's
 * own calls returned, and the first solve's hand targets and yaws are read at
 * the moment the web calls `settleHandContacts`. Converting them into the
 * seat frame and forming the reach correction repeat the closure's arithmetic,
 * in its order, so the generator then asserts what that arithmetic depends
 * on: the reconstructed shoulder equals the `rower-shoulder-*` node the web
 * placed, the real `solveRowerOarYaw` fed the recording reproduces both
 * solves' yaws, and every sample renders identically when the sweep is run
 * again in reverse (seek-exact, so no sample carries its predecessor's state).
 * Any failure refuses to write the fixture.
 *
 * Frames: every vector is in the seat frame `placeArms` solves in (the
 * `rower-athlete` group, which translates along the rail and never rotates;
 * asserted). `seat` is that group's position in the avatar group, so a
 * seat-frame vector plus `seat` is in the rig-root frame the port poses in.
 * The lane's own transform (course placement, bob, surge, hull roll) is a
 * rigid transform of the whole avatar group and is left at identity, as in
 * the other generators.
 *
 * Poses: the same two RowErg sweeps (64 samples each) as
 * `gen-rig-phase-parity.mjs`, echoed per sample, so the two fixtures compare
 * sample by sample.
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
const OUT_DEFAULT = join(REPO, "tests", "fixtures", "replay-athlete-oar-parity.json");

/** The reference commit this generator is pinned to (docs/source-map.md). */
const PINNED_COMMIT = "173c6facbcedef419ad39168c5e3e642abb7e57e";
const GENERATOR_VERSION = "gen-athlete-oar-parity/1.0.0";

/** The web sources whose evaluation this fixture captures. */
const SOURCE_FILES = [
  "renderer3d.ts",
  "renderer3dRowAvatar.ts",
  "renderer3dV4Motion.ts",
  "renderer3dV4Assets.ts",
  "renderer3dAvatarKit.ts",
  "rowRig.ts",
  "handGrip.ts",
  "figurePose.ts",
  "strokeModel.ts",
  "motionGraph.ts",
  "motion.ts",
];

/** The athlete pack the controller loads (web `static/replay-assets/`). */
const ASSET_FILES = ["rowplay-athlete-v4.glb", "rowplay-athlete-v4.contract.json"];

/** Avatar factory arguments, echoed for reproducibility. */
const AVATAR_ARGS = { accent: 0x3b82f6, castShadow: false, opacity: 1, bodySegments: 16, quality: "high" };

const SAMPLES_PER_SWEEP = 64;

/** The RowErg sweeps of `gen-rig-phase-parity.mjs`, unchanged. */
const SWEEPS = [
  { id: "base", strokeSeconds: 60 / 28, driveFrac: 0.38, strokeMeters: 11.0 },
  { id: "timing", strokeSeconds: 60 / 22, driveFrac: 0.44, strokeMeters: 11.0 },
];

/** Re-solve and identity tolerances of the self-checks (exact arithmetic replay). */
const REPRODUCE_TOLERANCE = 1e-12;

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function gitHead() {
  return execFileSync("git", ["-C", REFERENCE, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
}

/** 17-significant-digit JSON, byte-stable across Node releases (see gen-rig-phase-parity.mjs). */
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

/** The pose scheme of `gen-rig-phase-parity.mjs` (`poseFor`), unchanged. */
function poseFor(sweep, phaseIndex) {
  const cycle = phaseIndex / SAMPLES_PER_SWEEP;
  const phase = cycle * Math.PI * 2;
  const intensity = ((phaseIndex * 37) % SAMPLES_PER_SWEEP) / (SAMPLES_PER_SWEEP - 1);
  const drive = cycle < sweep.driveFrac;
  return {
    index: 7,
    phase,
    warpedPhase: phase,
    cycleFrac: cycle,
    driveFrac: sweep.driveFrac,
    drive,
    driveProgress: drive ? cycle / sweep.driveFrac : 1,
    recoveryProgress: drive ? 0 : (cycle - sweep.driveFrac) / (1 - sweep.driveFrac),
    strokeSeconds: sweep.strokeSeconds,
    strokeMeters: sweep.strokeMeters,
    rate: 60 / sweep.strokeSeconds,
    watts: 200,
    intensity,
    amplitude: 1,
    fatigue: 0,
    real: true,
  };
}

function named(root, name) {
  let found = null;
  root.traverse((o) => {
    if (o.name === name) found = o;
  });
  if (!found) throw new Error(`no node named ${name}`);
  return found;
}

const vec = (v) => [v.x, v.y, v.z];
const wrap = (value) => Math.atan2(Math.sin(value), Math.cos(value));

/** The body of a top-level function in `source`, for `new Function`. */
function functionBody(source, signature) {
  const start = source.indexOf(signature);
  if (start === -1) throw new Error(`function ${signature} not found`);
  const open = source.indexOf("{", start);
  let depth = 0;
  for (let i = open; i < source.length; i += 1) {
    if (source[i] === "{") depth += 1;
    else if (source[i] === "}") {
      depth -= 1;
      if (depth === 0) return `"use strict";${source.slice(open + 1, i)}\n`;
    }
  }
  throw new Error(`unbalanced braces in ${signature}`);
}

function constant(source, name) {
  const match = source.match(new RegExp(`const ${name} = (-?[0-9.]+);`));
  if (!match) throw new Error(`constant ${name} not found`);
  return Number(match[1]);
}

/**
 * Wrap the controller so every call `refineV4Targets` makes is logged with
 * the value it returned at that moment (vectors are copied: the closure goes
 * on to convert them in place). `onCall` runs before the call, so state the
 * web leaves for that call (the first solve, before `settleHandContacts`) can
 * be read.
 */
function recordingController(motion, log, onCall) {
  return new Proxy(motion, {
    get(target, property) {
      const value = Reflect.get(target, property, target);
      if (typeof value !== "function") return value;
      return (...args) => {
        onCall(property);
        const result = value.apply(target, args);
        log.push({
          method: property,
          side: typeof args[0] === "string" ? args[0] : null,
          result: result && typeof result === "object" && "x" in result ? result.clone() : result,
        });
        return result;
      };
    },
  });
}

/** The call sequence `refineV4Targets` must make; anything else is a new web law. */
const SAMPLING = [
  ["getShoulderWorld", "left"],
  ["getShoulderWorld", "right"],
  ["getHandContactOffsetWorld", "left"],
  ["getHandContactOffsetWorld", "right"],
  ["getArmReach", "left"],
  ["getArmReach", "right"],
];
const EXPECTED_CALLS = [
  ["getLegJointTargetWorld", "left"],
  ["getLegJointTargetWorld", "right"],
  ...SAMPLING,
  ["settleHandContacts", null],
  ...SAMPLING,
  ["restoreHandPoseAfterSettle", null],
];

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
  const sourceFileSha256s = {};
  for (const file of SOURCE_FILES) {
    sourceFileSha256s[file] = sha256(await readFile(join(REPLAY, file)));
  }
  const assetDir = join(REFERENCE, "static", "replay-assets");
  const assetSha256s = {};
  for (const file of ASSET_FILES) {
    assetSha256s[file] = sha256(await readFile(join(assetDir, file)));
  }

  const url = (file) => pathToFileURL(join(REPLAY, file)).href;
  const THREE = await import("three");
  const { makeRowerAvatar } = await import(url("renderer3dRowAvatar.ts"));
  const { installReplayV4MotionController } = await import(url("renderer3dV4Motion.ts"));
  const { fetchReplayV4Asset, tryCreateReplayV4AthleteInstance } = await import(
    url("renderer3dV4Assets.ts")
  );
  const { replayV4ArmContactReach } = await import(url("renderer3d.ts"));
  const { sampleRowerMotionGraph } = await import(url("motionGraph.ts"));
  const rowRig = await import(url("rowRig.ts"));
  const handGrip = await import(url("handGrip.ts"));
  const { SKI_POLE_GRIP_RADIUS, SKI_POLE_THUMB_OPPOSE } = await import(url("skiEquipment.ts"));
  const { BIKE_RIG } = await import(url("bikeRig.js"));

  // The renderer's RowErg wiring, evaluated from `renderer3d.ts` itself so a
  // change there is a change here (both functions are module-private).
  const rendererSource = await readFile(join(REPLAY, "renderer3d.ts"), "utf8");
  const wiringScope = [
    "HAND_FIST_CENTRE",
    "handChannelCentre",
    "ROWER_SCULL_GRIP",
    "SKI_POLE_GRIP_RADIUS",
    "SKI_POLE_THUMB_OPPOSE",
    "BIKE_RIG",
  ];
  const wiringValues = [
    handGrip.HAND_FIST_CENTRE,
    handGrip.handChannelCentre,
    rowRig.ROWER_SCULL_GRIP,
    SKI_POLE_GRIP_RADIUS,
    SKI_POLE_THUMB_OPPOSE,
    BIKE_RIG,
  ];
  const gripEffectorOffsets = new Function(
    ...wiringScope,
    "sport",
    functionBody(rendererSource, "function gripEffectorOffsets("),
  ).bind(null, ...wiringValues);
  const gripContractFor = new Function(
    ...wiringScope,
    "sport",
    functionBody(rendererSource, "function gripContractFor("),
  ).bind(null, ...wiringValues);
  const effectorOffsets = gripEffectorOffsets("rower");
  const gripContract = gripContractFor("rower");

  // `placeArms`' closure constants (renderer3dRowAvatar.ts), for rebuilding
  // the requested reach from the recorded arm reach and draw.
  const rowAvatarSource = await readFile(join(REPLAY, "renderer3dRowAvatar.ts"), "utf8");
  const upperArmLength = constant(rowAvatarSource, "UPPER_ARM_LENGTH");
  const forearmLength = constant(rowAvatarSource, "FOREARM_LENGTH");
  const upperArmShare = upperArmLength / (upperArmLength + forearmLength);
  const oarYawCatch = constant(rowAvatarSource, "OAR_YAW_CATCH");
  const oarYawSpan = constant(rowAvatarSource, "OAR_DRAW_YAW") - oarYawCatch;
  const clamp = THREE.MathUtils.clamp;
  // `requestedRowerWristReach`, in the closure's order.
  const requestedWristReach = (armReach, draw) => {
    const upper = armReach * upperArmShare;
    const forearm = armReach - upper;
    return (
      rowRig.rowerReachForFlexion(
        rowRig.ROWER_DRAW_SOFT_FLEXION +
          draw * (rowRig.ROWER_DRAW_FINISH_FLEXION - rowRig.ROWER_DRAW_SOFT_FLEXION),
        upper,
        forearm,
      ) - 0.002
    );
  };

  // The production asset load (renderer3dLoader.ts → loadReplayV4Asset).
  const glb = await readFile(join(assetDir, "rowplay-athlete-v4.glb"));
  const template = await fetchReplayV4Asset(
    async () =>
      new Response(new Uint8Array(glb.buffer, glb.byteOffset, glb.byteLength), { status: 200 }),
  );

  const avatar = makeRowerAvatar(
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
    sport: "rower",
    parent: avatar.group,
    fallbackRoot: avatar.group,
    instance,
    targets: avatar.v4Targets,
    quality: AVATAR_ARGS.quality,
    castShadow: AVATAR_ARGS.castShadow,
    receiveShadow: false,
    effectorOffsets,
    gripContract,
  });
  if (!motion) throw new Error("no athlete controller");
  if (motion.root.parent !== avatar.group) throw new Error("athlete root is not on the avatar");
  const armContactReach = Math.min(
    replayV4ArmContactReach("rower", template.effectors.leftHand),
    replayV4ArmContactReach("rower", template.effectors.rightHand),
  );
  avatar.setV4ArmReach(armContactReach);

  const group = avatar.group;
  const rower = named(group, "rower-athlete");
  const sides = [-1, 1].map((side) => {
    const suffix = side < 0 ? "left" : "right";
    return {
      side,
      name: suffix,
      oar: named(group, `rower-oar-${suffix}`),
      anchor: named(group, `rower-hand-contact-${suffix}`),
      shoulder: named(group, `rower-shoulder-${suffix}`),
    };
  });

  /** Render one pose in the renderer's order and record the solve. */
  const render = (pose) => {
    const log = [];
    let firstSolve = null;
    const proxy = recordingController(motion, log, (method) => {
      if (method !== "settleHandContacts") return;
      // `placeArms` has just run with the first sampling: its hand targets
      // and yaws are the first solve's.
      firstSolve = sides.map((s) => ({
        handTarget: vec(avatar.v4HandTargets[s.name]),
        yaw: s.oar.rotation.y,
      }));
    });
    avatar.animate(pose.phase, false, pose, 0);
    scene.updateMatrixWorld(true);
    if (!motion.prepare(pose)) throw new Error(`prepare: ${motion.root.userData.replayV4Failure}`);
    if (!motion.orientHandsToTargets()) {
      throw new Error(`orientHandsToTargets: ${motion.root.userData.replayV4Failure}`);
    }
    avatar.refineV4Targets(proxy);
    scene.updateMatrixWorld(true);
    avatar.resolveWorldContacts?.();
    if (!motion.constrain()) throw new Error(`constrain: ${motion.root.userData.replayV4Failure}`);
    scene.updateMatrixWorld(true);
    if (motion.root.userData.replayV4Failure !== undefined) {
      throw new Error(`controller failure: ${motion.root.userData.replayV4Failure}`);
    }

    const calls = log.map((entry) => [entry.method, entry.side]);
    if (JSON.stringify(calls) !== JSON.stringify(EXPECTED_CALLS)) {
      throw new Error(
        `refineV4Targets made ${JSON.stringify(calls)}, expected ${JSON.stringify(EXPECTED_CALLS)}`,
      );
    }
    if (!firstSolve) throw new Error("settleHandContacts was never called");
    if (rower.quaternion.x !== 0 || rower.quaternion.y !== 0 || rower.quaternion.z !== 0) {
      throw new Error("the seat frame rotated; the recorded frame conversion no longer holds");
    }

    // One sampling pass (`sampleV4ArmRefinement`) in the seat frame, in the
    // closure's order: origin = world shoulder + world offset, both converted,
    // and the seat-frame offset re-formed from the converted pair.
    const sampled = (offset) =>
      sides.map((s, index) => {
        const at = (call) => log[offset + call * 2 + index].result;
        const shoulder = rower.worldToLocal(at(0).clone());
        const reachOrigin = rower.worldToLocal(at(0).clone().add(at(1)));
        const contactOffset = reachOrigin.clone().sub(shoulder);
        return { shoulder, reachOrigin, contactOffset, armReach: at(2) };
      });
    const first = sampled(2);
    const second = sampled(2 + SAMPLING.length + 1);

    const graph = sampleRowerMotionGraph(pose);
    const draw = clamp(graph.body.armDraw.value, 0, 1);
    const sideRecords = sides.map((s, index) => {
      const pin = s.oar.position.clone().sub(rower.position);
      const inboard = s.anchor.position.x;
      const roll = s.oar.rotation.z;
      const preferredYaw = s.side * (oarYawCatch + draw * oarYawSpan);
      const solve = (sample, requestedReach) =>
        rowRig.solveRowerOarYaw(
          sample.reachOrigin,
          pin.x,
          pin.y,
          pin.z,
          inboard,
          roll,
          requestedReach,
          preferredYaw,
          true,
        );
      const final = second[index];
      // `refineV4Targets`: wrist = first-solve hand target − settled offset;
      // the correction is that wrist's overshoot of the structural reach.
      const wrist = new THREE.Vector3(...firstSolve[index].handTarget).sub(final.contactOffset);
      const reachCorrection = Math.max(
        0,
        wrist.distanceTo(final.shoulder) - (final.armReach - 0.002),
      );
      const requestedReach = requestedWristReach(final.armReach, draw) - reachCorrection;
      const renderedYaw = s.oar.rotation.y;

      // Self-checks: the recording is what the web solved from.
      const shoulderNode = s.shoulder.position;
      const shoulderGap = final.shoulder.distanceTo(shoulderNode);
      if (!(shoulderGap <= REPRODUCE_TOLERANCE)) {
        throw new Error(
          `${s.name} shoulder: recorded ${vec(final.shoulder)} vs rower-shoulder node ` +
            `${vec(shoulderNode)} (${shoulderGap})`,
        );
      }
      const firstReach = requestedWristReach(first[index].armReach, draw);
      const firstGap = Math.abs(wrap(solve(first[index], firstReach) - firstSolve[index].yaw));
      const finalGap = Math.abs(wrap(solve(final, requestedReach) - renderedYaw));
      if (!(firstGap <= REPRODUCE_TOLERANCE && finalGap <= REPRODUCE_TOLERANCE)) {
        throw new Error(
          `${s.name} yaw re-solve: first ${firstGap}, final ${finalGap} — an observable is ` +
            "not what the web solved from; do not write the fixture",
        );
      }

      return {
        side: s.side,
        shoulder: vec(final.shoulder),
        contactOffset: vec(final.contactOffset),
        reachOrigin: vec(final.reachOrigin),
        armReach: final.armReach,
        reachCorrection,
        requestedReach,
        pin: vec(pin),
        inboard,
        roll,
        preferredYaw,
        renderedYaw,
        firstSolve: {
          shoulder: vec(first[index].shoulder),
          contactOffset: vec(first[index].contactOffset),
          reachOrigin: vec(first[index].reachOrigin),
          requestedReach: firstReach,
          handTarget: firstSolve[index].handTarget,
          yaw: firstSolve[index].yaw,
        },
      };
    });
    return { armDraw: draw, seat: vec(rower.position), sides: sideRecords };
  };

  const poses = [];
  for (const sweep of SWEEPS) {
    for (let i = 0; i < SAMPLES_PER_SWEEP; i++) {
      poses.push({ sweep: sweep.id, phaseIndex: i, pose: poseFor(sweep, i) });
    }
  }
  const samples = poses.map(({ sweep, phaseIndex, pose }) => ({
    sweep,
    phaseIndex,
    pose,
    meters: 0,
    ...render(pose),
  }));

  // Seek-exactness: every sample again, in reverse order (a different
  // predecessor for each), must render the same bits.
  for (let k = poses.length - 1; k >= 0; k--) {
    const again = render(poses[k].pose);
    const before = JSON.stringify(samples[k].sides);
    if (JSON.stringify(again.sides) !== before) {
      throw new Error(
        `sample ${k} (${poses[k].sweep} ${poses[k].phaseIndex}) renders differently after a ` +
          "different predecessor; the drive is not seek-exact — do not write the fixture",
      );
    }
  }

  const corrected = samples.reduce(
    (count, sample) => count + sample.sides.filter((side) => side.reachCorrection > 0).length,
    0,
  );
  const fixture = {
    schema: "rowplay-qt.replay-athlete-oar-parity.v1",
    description:
      "RowErg oar solve of the web's authored athlete (placeArms with the sampled skeleton, " +
      "renderer3dRowAvatar.ts refineV4Targets), driven through the real avatar and athlete " +
      "controller in the renderer's order: per sample and side the sampled shoulder, " +
      "contact offset, reach origin, arm reach, reach correction, requested reach, oar pin, " +
      "inboard lever, blade roll, preferred yaw and rendered oar yaw, plus the first solve. " +
      "Vectors in the seat frame (rower-athlete group); seat + vector is the rig-root frame. " +
      "Regenerate with tools/gen-athlete-oar-parity.mjs.",
    sourceCommit: head,
    generatorVersion: GENERATOR_VERSION,
    sourceFileSha256s,
    assetSha256s,
    avatarArgs: AVATAR_ARGS,
    wiring: {
      effectorOffsets: {
        leftHand: { ...effectorOffsets.leftHand },
        rightHand: { ...effectorOffsets.rightHand },
      },
      gripContract: { ...gripContract },
      armContactReach,
    },
    samplesPerSweep: SAMPLES_PER_SWEEP,
    sweeps: SWEEPS,
    sampleCount: samples.length,
    samples,
  };
  await writeFile(out, stableStringify(fixture) + "\n");
  console.log(
    `wrote ${out} (${samples.length} samples, ${corrected} corrected sides, ` +
      `${Object.keys(sourceFileSha256s).length} hashed sources)`,
  );
  return 0;
}

process.exit(await main());
