// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * Generate the RowErg hull-roll parity fixture (issue #186).
 *
 * One command, from the repository root (needs `pnpm install` in
 * reference/rowplay first, Node >= 23.6):
 *
 *   node --experimental-transform-types tools/gen-hull-roll-parity.mjs
 *
 * The web rolls a lane's athlete group in `renderer3d.ts`'s `placeAvatar`:
 * `rotation.z = (ambientRoll + strokeRoll) · rollDamp`, where the RowErg
 * avatar's `animate` returns `rollDamp = 1 − 0.8 · bladeWater` — the buried
 * spoons stabilise the shell like outriggers through the drive. The port's
 * `course::accents` composed the same roll undamped, so the hull rolled up to
 * five times further than the web's and sank one blade at mid-drive.
 *
 * Instrument (AGENTS.md, "Parity is the test oracle": record what the web
 * renders, not how it computes): the real RowErg avatar, parented under a
 * lane group as `renderer3d.ts` parents `liveAvatar.group` under `liveBoat`,
 * placed by the real `CourseRenderer3D.prototype.placeAvatar`. The renderer
 * itself needs a DOM and a GPU context, so `placeAvatar` runs against a host
 * object carrying only the renderer fields it reads — `animPhase`,
 * `reduceMotion`, `sport`, `profile` (the RowErg entry of `SPORT_PROFILES`,
 * read from the source) and the real `loopAngle`. The host and its profile
 * are proxies that throw on any other read, so a `placeAvatar` that starts
 * reading another renderer field refuses the run instead of seeing
 * `undefined`. The recorded observables are the lane's rendered transforms:
 * the athlete group's `rotation.z` (the hull roll), `position.y` (bob) and
 * `position.z` (surge), and the lane group's position and yaw.
 *
 * Inputs, recorded beside them: the pose (echoed), the renderer's
 * `animPhase` and cadence, the cues the avatar's `animate` returned to
 * `placeAvatar` (observed by wrapping `animate`), and `bladeWater` from the
 * web's own `sampleRowerMotionGraph` on the same pose. The generator then
 * checks its reconstruction against the rendered value — the roll rebuilt
 * from the recorded inputs must equal `rotation.z` — and refuses to write
 * when it does not, when the returned `rollDamp` is not `1 − 0.8 · bladeWater`,
 * when no sample has its blades fully buried (the damping must be covered),
 * or when a sample renders other bits once the sweep is run again in reverse
 * (seek-exact, so no sample carries its predecessor's state).
 *
 * The reference checkout must be the pinned commit with no local edits: the
 * generator imports the checkout's files, so an edited or untracked file
 * there would be recorded as the web's behaviour.
 *
 * Poses: the two RowErg sweeps of `gen-rig-phase-parity.mjs` (64 samples
 * each), so the fixtures compare sample by sample.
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
const OUT_DEFAULT = join(REPO, "tests", "fixtures", "replay-hull-roll-parity.json");

/** The reference commit this generator is pinned to (docs/source-map.md). */
const PINNED_COMMIT = "173c6facbcedef419ad39168c5e3e642abb7e57e";
const GENERATOR_VERSION = "gen-hull-roll-parity/1.0.0";

/** The web sources whose evaluation this fixture captures. */
const SOURCE_FILES = [
  "renderer3d.ts",
  "renderer3dRowAvatar.ts",
  "renderer3dAvatarKit.ts",
  "strokeModel.ts",
  "motionGraph.ts",
  "motion.ts",
];

/** Avatar factory arguments, echoed for reproducibility. */
const AVATAR_ARGS = { accent: 0x3b82f6, castShadow: false, opacity: 1, bodySegments: 16, quality: "high" };

const SAMPLES_PER_SWEEP = 64;

/**
 * The RowErg sweeps of `gen-rig-phase-parity.mjs`, unchanged, plus the
 * renderer clock: `animPhase` advances by `animPhaseStep` per sample from
 * `animPhaseStart`, so the ambient rock is sampled across its whole period
 * at every point of the stroke, and the lane advances `metersStep` per
 * sample so the placement is exercised round the loop.
 */
const SWEEPS = [
  {
    id: "base",
    strokeSeconds: 60 / 28,
    driveFrac: 0.38,
    strokeMeters: 11.0,
    animPhaseStart: 0.25,
    animPhaseStep: 0.7,
    metersStep: 7.5,
  },
  {
    id: "timing",
    strokeSeconds: 60 / 22,
    driveFrac: 0.44,
    strokeMeters: 11.0,
    animPhaseStart: 1.9,
    animPhaseStep: 1.15,
    metersStep: 13.25,
  },
];

/** Live lane radius (`CourseRenderer3D.loopRadius`). */
const LIVE_RADIUS = 30;

/**
 * Bound on the reconstruction self-check. The rebuilt roll repeats the web's
 * arithmetic in its order, so it is expected bit-identical; the bound only
 * leaves room for an ULP should an engine fuse an operation.
 */
const RECONSTRUCTION_TOLERANCE = 1e-15;

/** A sample counts as buried when its blades are fully in the water. */
const BURIED = 0.999;

/** Warm-up `placeAvatar` calls per sample (see gen-rig-phase-parity.mjs). */
const WARMUP_ITERATIONS = 10;

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function git(...args) {
  return execFileSync("git", ["-C", REFERENCE, ...args], { encoding: "utf8" }).trim();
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

/** A proxy that throws on a read of any property `target` does not own. */
function strict(target, what) {
  return new Proxy(target, {
    get(object, property, receiver) {
      if (typeof property === "string" && !Object.hasOwn(object, property)) {
        throw new Error(
          `placeAvatar read ${what}.${property}, which this generator does not supply: ` +
            `a new renderer input, so the instrument must be extended before it can record`,
        );
      }
      return Reflect.get(object, property, receiver);
    },
  });
}

/**
 * The RowErg entry of `renderer3d.ts`'s module-private `SPORT_PROFILES`: the
 * three fields `placeAvatar` reads, taken from the source text.
 */
function rowerProfile(source) {
  const table = source.indexOf("const SPORT_PROFILES");
  const start = source.indexOf("rower: {", table);
  const end = source.indexOf("skierg: {", start);
  if (table === -1 || start === -1 || end === -1) throw new Error("SPORT_PROFILES.rower not found");
  const block = source.slice(start, end);
  const field = (name, pattern) => {
    const match = block.match(new RegExp(`\\b${name}: (${pattern}),`));
    if (!match) throw new Error(`SPORT_PROFILES.rower.${name} not found`);
    return match[1];
  };
  return {
    roll: field("roll", "true|false") === "true",
    bobAmp: Number(field("bobAmp", "-?[0-9.]+")),
    surgeAmp: Number(field("surgeAmp", "-?[0-9.]+")),
  };
}

async function main() {
  const out = process.argv[2] ? resolve(process.argv[2]) : OUT_DEFAULT;
  const head = git("rev-parse", "HEAD");
  if (head !== PINNED_COMMIT) {
    console.error(
      `reference/rowplay is at ${head}, expected the pinned ${PINNED_COMMIT}.\n` +
        `Check out the pinned commit (docs/source-map.md) or update the pin in this script.`,
    );
    return 1;
  }
  const edits = git("status", "--porcelain", "--untracked-files=all");
  if (edits !== "") {
    console.error(
      `reference/rowplay has local edits; the fixture must record the pinned commit as committed:\n${edits}`,
    );
    return 1;
  }
  const sourceFileSha256s = {};
  for (const file of SOURCE_FILES) {
    sourceFileSha256s[file] = sha256(await readFile(join(REPLAY, file)));
  }

  const url = (file) => pathToFileURL(join(REPLAY, file)).href;
  const THREE = await import("three");
  const { CourseRenderer3D } = await import(url("renderer3d.ts"));
  const { makeRowerAvatar } = await import(url("renderer3dRowAvatar.ts"));
  const { sampleRowerMotionGraph } = await import(url("motionGraph.ts"));
  const profile = rowerProfile(await readFile(join(REPLAY, "renderer3d.ts"), "utf8"));
  if (!profile.roll) throw new Error("the RowErg profile no longer rolls: nothing to record");
  const placeAvatar = CourseRenderer3D.prototype.placeAvatar;
  const loopAngle = CourseRenderer3D.prototype.loopAngle;
  if (typeof placeAvatar !== "function" || typeof loopAngle !== "function") {
    throw new Error("CourseRenderer3D.placeAvatar / loopAngle not found");
  }

  const avatar = makeRowerAvatar(
    AVATAR_ARGS.accent,
    AVATAR_ARGS.castShadow,
    AVATAR_ARGS.opacity,
    AVATAR_ARGS.bodySegments,
    AVATAR_ARGS.quality,
  );
  if (avatar.v4Motion) throw new Error("the procedural avatar unexpectedly carries a V4 athlete");
  // Observe the cues `animate` hands back to `placeAvatar`.
  const animate = avatar.animate;
  let lastCues = null;
  avatar.animate = (...args) => {
    lastCues = animate(...args);
    return lastCues;
  };
  const scene = new THREE.Scene();
  const lane = new THREE.Group();
  lane.add(avatar.group);
  scene.add(lane);
  const host = strict(
    {
      animPhase: 0,
      reduceMotion: false,
      sport: "rower",
      profile: strict(profile, "profile"),
      loopAngle,
    },
    "this",
  );

  const render = (sweep, i) => {
    const pose = poseFor(sweep, i);
    const animPhase = sweep.animPhaseStart + i * sweep.animPhaseStep;
    const cadence = pose.rate;
    const meters = i * sweep.metersStep;
    host.animPhase = animPhase;
    const placement = { x: 0, z: 0, tx: 0, tz: 0, y: 0 };
    for (let w = 0; w < WARMUP_ITERATIONS; w++) {
      placeAvatar.call(host, lane, avatar, LIVE_RADIUS, meters, cadence, pose, placement);
    }
    const cues = { ...lastCues };
    return {
      pose,
      animPhase,
      cadence,
      meters,
      cues,
      rendered: {
        roll: avatar.group.rotation.z,
        bob: avatar.group.position.y,
        surge: avatar.group.position.z,
        laneX: lane.position.x,
        laneZ: lane.position.z,
        laneYaw: lane.rotation.y,
        rollOrder: avatar.group.rotation.order,
        otherRotation: [avatar.group.rotation.x, avatar.group.rotation.y],
      },
    };
  };

  const order = [];
  for (const sweep of SWEEPS) {
    for (let i = 0; i < SAMPLES_PER_SWEEP; i++) order.push([sweep, i]);
  }
  const forward = order.map(([sweep, i]) => render(sweep, i));
  const reverse = [...order].reverse().map(([sweep, i]) => render(sweep, i)).reverse();

  const samples = [];
  let buried = 0;
  let largestDampedDifference = 0;
  forward.forEach((sample, n) => {
    const [sweep, i] = order[n];
    const tag = `${sweep.id}[${i}]`;
    const again = reverse[n].rendered;
    for (const key of ["roll", "bob", "surge", "laneX", "laneZ", "laneYaw"]) {
      if (!Object.is(again[key], sample.rendered[key])) {
        throw new Error(`${tag}: ${key} renders ${sample.rendered[key]} forward, ${again[key]} in reverse`);
      }
    }
    // The group must only roll about its local z (Euler XYZ with x = y = 0),
    // so `rotation.z` is the whole hull roll.
    if (sample.rendered.otherRotation.some((v) => v !== 0) || sample.rendered.rollOrder !== "XYZ") {
      throw new Error(`${tag}: the athlete group turns about more than its z axis`);
    }
    const graph = sampleRowerMotionGraph(sample.pose);
    const bladeWater = graph.contacts.bladeWater.value;
    const { cues } = sample;
    if (!("rollDamp" in cues) || !Object.is(cues.rollDamp, 1 - 0.8 * bladeWater)) {
      throw new Error(`${tag}: rollDamp ${cues.rollDamp} is not 1 − 0.8 · bladeWater (${bladeWater})`);
    }
    if (!Object.is(cues.surge, graph.accents.surge.value) || !Object.is(cues.vertical, graph.accents.vertical.value)) {
      throw new Error(`${tag}: the avatar's cues are not its motion graph's accents`);
    }
    const ambient = Math.sin(sample.animPhase + sample.cadence * 0.05) * 0.035;
    const undamped = ambient + cues.surge * 0.045;
    const rebuilt = undamped * (1 - 0.8 * bladeWater);
    if (!(Math.abs(rebuilt - sample.rendered.roll) <= RECONSTRUCTION_TOLERANCE)) {
      throw new Error(`${tag}: rebuilt roll ${rebuilt} vs rendered ${sample.rendered.roll}`);
    }
    if (bladeWater >= BURIED) {
      buried += 1;
      largestDampedDifference = Math.max(largestDampedDifference, Math.abs(undamped - sample.rendered.roll));
    }
    samples.push({
      sweep: sweep.id,
      phaseIndex: i,
      pose: sample.pose,
      inputs: {
        animPhase: sample.animPhase,
        cadence: sample.cadence,
        meters: sample.meters,
        radius: LIVE_RADIUS,
        vertical: cues.vertical,
        surge: cues.surge,
        bladeWater,
        rollDamp: cues.rollDamp,
      },
      rendered: {
        roll: sample.rendered.roll,
        bob: sample.rendered.bob,
        surge: sample.rendered.surge,
        laneX: sample.rendered.laneX,
        laneZ: sample.rendered.laneZ,
        laneYaw: sample.rendered.laneYaw,
      },
    });
  });
  if (buried === 0 || largestDampedDifference < 1e-3) {
    throw new Error(
      `the sweep does not exercise the damping: ${buried} buried samples, largest damped difference ${largestDampedDifference}`,
    );
  }

  const fixture = {
    schema: "rowplay.replay.hull-roll-parity.v1",
    description:
      "RowErg lane accents as the web renders them: the athlete group's hull roll (rotation.z, damped by the avatar's rollDamp = 1 − 0.8 · bladeWater while the blades are buried), bob (position.y) and surge (position.z), and the lane's course position and yaw, from the real CourseRenderer3D.placeAvatar driving the real RowErg avatar at the pinned rowplay commit, with the renderer clock, cadence, the avatar's returned cues and the motion graph's bladeWater recorded beside each sample.",
    sourceCommit: head,
    generatorVersion: GENERATOR_VERSION,
    sourceFileSha256s,
    avatarArgs: AVATAR_ARGS,
    profile,
    samplesPerSweep: SAMPLES_PER_SWEEP,
    sweeps: SWEEPS,
    sampleCount: samples.length,
    buriedSampleCount: buried,
    samples,
  };
  await writeFile(out, stableStringify(fixture) + "\n");
  console.log(
    `wrote ${out} (${samples.length} samples, ${buried} with the blades buried; ` +
      `largest roll the damping removed ${largestDampedDifference.toFixed(4)} rad)`,
  );
  return 0;
}

process.exit(await main());
