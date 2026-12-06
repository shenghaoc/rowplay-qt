// SPDX-License-Identifier: GPL-3.0-or-later
// Converts the rowplay web locales into ID-based Qt Linguist (.ts) files.
//
// The web dictionaries (`reference/rowplay/src/lib/locales/{en,zh,de,es,fr,ja}.ts`)
// are nested key objects with `{name}` placeholders and per-key English
// fallback. Each leaf becomes one ID-based Qt message: the id is the dotted
// web key (`dashboard.title`), <source> stays EMPTY (the canonical lupdate
// -idbased shape — lrelease only embeds the id lookup when the source is
// empty, verified against Qt 6.11.2), the English text goes to <oldsource>
// for translator context, and <translation> is the locale text — filled with
// the English value when the locale lacks the key, exactly like the web
// fallback. QML resolves them with
// `qsTrId(id)` through the `Tr.t(id, vars)` helper (no numerus forms: the web
// has no plural rules).
//
// The desktop supplement (DESKTOP_SUPPLEMENT below) adds the few ids the web
// has no use for, and its access-key table (ACCESS_KEYS) one marked id per
// key with an access key on Windows and Linux. Each carries SUPPLEMENT_NOTE
// as its <extracomment>, which lrelease leaves out of the .qm and which the
// parity test reads to tell supplement ids from web ids.
//
// Usage (Node >= 23.6, or >= 22.6 with --experimental-strip-types):
//   node tools/convert-locales.mjs                 # regenerate i18n/rowplay_*.ts
//   node tools/convert-locales.mjs --check         # fail unless committed files match
//   node tools/convert-locales.mjs --locales DIR   # non-default web checkout
//
// The generated .ts files are committed; CI has no `reference/` checkout, so
// --check only runs where the web repo is present (the parity test in
// crates/rowplay-viewmodel skips regeneration the same way).

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

// The catalogues must be reproducible from the web commit pinned in
// docs/source-map.md. Same guard as tools/gen-ski-arm-hand-window.mjs:
// a stale reference/rowplay checkout silently regenerates reverted
// strings (observed: the web's restored fr dashboard.emptyTrend
// placeholder came back dropped).
const PINNED_COMMIT = "173c6facbcedef419ad39168c5e3e642abb7e57e";

const LANGUAGES = ["en", "zh", "de", "es", "fr", "ja"];

// Desktop-only ids: concepts the desktop app has and the web has no use for,
// so the web will never carry a key for them. Web keys come first (AGENTS.md,
// "Internationalisation"): an entry is added here only when no web key fits,
// and each one is listed in docs/source-map.md. `en` is required; a language
// without its own value inherits the English one, the web's fallback rule.
// Every value of an entry has the same `{name}` placeholders as `en`. If the
// web grows one of these keys, generation fails until the entry comes out.
//
// The entry and its `{ … }` open on the same line, one entry per line or
// block: crates/rowplay-viewmodel/tests/i18n_parity.rs reads the ids from
// this block's text to check the catalogues against it without Node.
const DESKTOP_SUPPLEMENT = new Map([
  // Studio's explicit replay-motion toggle (the web follows the OS
  // preference and has no toggle). Apple's wording for the OS setting.
  ["settings.reduceMotion", {
    en: "Reduce motion",
    zh: "减弱动态效果",
    de: "Bewegung reduzieren",
    es: "Reducir movimiento",
    fr: "Réduire les animations",
    ja: "視差効果を減らす",
  }],
  // The label of the settings switch (#65). The web has no demo-mode
  // switch: its `common.demoMode` is a lower-case badge ("demo mode"), and
  // the desktop's sentence-case rule forbids case transforms in QML. The
  // words are the web's own `common.demoMode` in each language.
  ["settings.demoMode", {
    en: "Demo mode",
    zh: "演示模式",
    de: "Demo-Modus",
    es: "Modo demo",
    fr: "Mode démo",
    ja: "デモモード",
  }],
  // The replay route's navigation-stack back button (#65), which returns
  // to the workout. The web's replay is a page whose link goes to the
  // dashboard (`replay.back`, "Back to dashboard"); it has no stack to
  // step back through.
  ["common.back", {
    en: "Back",
    zh: "返回",
    de: "Zurück",
    es: "Atrás",
    fr: "Retour",
    ja: "戻る",
  }],
  // Why the detail's Replay button is disabled (#64). The web replays a
  // workout without per-stroke data from its splits, so its Replay is never
  // unavailable; the desktop needs the strokes. Terms from the web's own
  // `common.replay` and stroke-data strings in each language.
  ["replay.noStrokeDataHint", {
    en: "Replay needs per-stroke data",
    zh: "回放需要逐桨数据",
    de: "Replay benötigt Schlagdaten",
    es: "El replay necesita datos de palada",
    fr: "Le replay nécessite des données de coups",
    ja: "リプレイにはストロークデータが必要です",
  }],
  // The in-app version line (the web shows no version).
  ["settings.appVersion", {
    en: "Version {version}",
    zh: "版本 {version}",
    de: "Version {version}",
    es: "Versión {version}",
    fr: "Version {version}",
    ja: "バージョン {version}",
  }],
  // Phase 8 live-mode panel: a manual refresh, an empty last check, the demo
  // stub and the Retry-After countdown; the web's live mode has none of them.
  // The words follow the web's own liveMode strings in each language.
  ["liveMode.refresh", {
    en: "Check now",
    zh: "立即检查",
    de: "Jetzt prüfen",
    es: "Comprobar ahora",
    fr: "Vérifier maintenant",
    ja: "今すぐ確認",
  }],
  // A dash, the same in every language.
  ["liveMode.neverUpdated", { en: "—" }],
  ["liveMode.notImplemented", {
    en: "Demo live poll is not implemented yet",
    zh: "演示模式的实时轮询尚未实现",
    de: "Die Live-Abfrage im Demo-Modus ist noch nicht implementiert",
    es: "La consulta en vivo del modo demo aún no está implementada",
    fr: "L’interrogation en direct du mode démo n’est pas encore implémentée",
    ja: "デモモードのライブ確認はまだ実装されていません",
  }],
  ["liveMode.rateLimitRetry", {
    en: "Rate limit reached — retrying in {seconds}s",
    zh: "已达到速率限制——{seconds} 秒后重试",
    de: "Ratenlimit erreicht — neuer Versuch in {seconds} s",
    es: "Límite de frecuencia alcanzado — nuevo intento en {seconds} s",
    fr: "Limite de débit atteinte — nouvel essai dans {seconds} s",
    ja: "レート制限に達しました — {seconds} 秒後に再試行します",
  }],
  // The About dialog's button that opens the app's log folder, and the line
  // shown when no file manager opens it (#172). The web keeps no log on the
  // user's machine. "Log" is the platforms' word for an app log, kept apart
  // from the logbook: de "Protokoll" (the web says "Logbuch"), es
  // "registros" ("diario"), ja "ログ" ("ログブック").
  ["about.openLogFolder", {
    en: "Open log folder",
    zh: "打开日志文件夹",
    de: "Protokollordner öffnen",
    es: "Abrir la carpeta de registros",
    fr: "Ouvrir le dossier des journaux",
    ja: "ログフォルダーを開く",
  }],
  ["about.logFolderFailed", {
    en: "Could not open the log folder",
    zh: "无法打开日志文件夹",
    de: "Protokollordner konnte nicht geöffnet werden",
    es: "No se pudo abrir la carpeta de registros",
    fr: "Impossible d’ouvrir le dossier des journaux",
    ja: "ログフォルダーを開けませんでした",
  }],
  // The Windows / Linux application menu's About item (#172), which opens
  // the About dialog macOS reaches from its own application menu. The web
  // has no About. Each platform's usual "About <app>" wording.
  ["nav.about", {
    en: "About {app}",
    zh: "关于 {app}",
    de: "Über {app}",
    es: "Acerca de {app}",
    fr: "À propos de {app}",
    ja: "{app} について",
  }],
  // The token group's notice while the OS keychain is unavailable (#172).
  // The web keeps the token in a sealed cookie and has no keychain. The
  // token is the web's own word in each language (`auth.useToken`: 令牌,
  // Token, token, jeton, トークン).
  ["token.keychainUnavailable", {
    en: "The system keychain is unavailable, so the token cannot be saved. The log has the details.",
    zh: "系统钥匙串不可用，无法保存令牌。详情请查看日志。",
    de: "Der Schlüsselbund des Systems ist nicht verfügbar, daher kann das Token nicht gespeichert werden. Details stehen im Protokoll.",
    es: "El llavero del sistema no está disponible, así que no se puede guardar el token. Los detalles están en el registro.",
    fr: "Le trousseau du système n’est pas disponible : le jeton ne peut pas être enregistré. Le journal en donne le détail.",
    ja: "システムのキーチェーンを利用できないため、トークンを保存できません。詳細はログを確認してください。",
  }],
]);

// The <extracomment> on every supplement message, in every catalogue. The
// parity test matches it exactly.
const SUPPLEMENT_NOTE =
  "Desktop supplement: no web key (tools/convert-locales.mjs, docs/source-map.md).";

/** `{name}` placeholder tokens, the web `interpolate` syntax. */
function placeholders(text) {
  return [...text.matchAll(/\{([A-Za-z0-9_]+)\}/g)].map((m) => m[1]).sort();
}

/**
 * Checks DESKTOP_SUPPLEMENT against the web's English keys: known languages,
 * an English value, no id the web already has, and one placeholder set per
 * entry. Returns the problems found.
 */
function supplementProblems(english) {
  const problems = [];
  for (const [id, values] of DESKTOP_SUPPLEMENT) {
    if (typeof values.en !== "string" || values.en.length === 0) {
      problems.push(`${id}: no English value`);
      continue;
    }
    if (english.has(id)) {
      problems.push(
        `${id}: the web has this key now; remove the supplement entry so the web's translations are used`,
      );
    }
    const expected = placeholders(values.en).join(",");
    for (const [language, value] of Object.entries(values)) {
      if (!LANGUAGES.includes(language)) {
        problems.push(`${id}: unknown language ${language}`);
      } else if (typeof value !== "string" || value.length === 0) {
        problems.push(`${id}: empty ${language} value`);
      } else if (placeholders(value).join(",") !== expected) {
        problems.push(
          `${id}: ${language} placeholders {${placeholders(value).join("},{")}} differ from en {${placeholders(values.en).join("},{")}}`,
        );
      }
    }
  }
  return problems;
}

// Access keys (mnemonics) for Windows and Linux: issue #104, ADR 0019. This
// table is part of the desktop supplement.
//
// The web carries no `&`, and a letter has to occur in each language's own
// word, so the letters cannot come from the web catalogues or from the
// English. This table holds them per key and language. The key is a web key
// or a DESKTOP_SUPPLEMENT id, and for each one the generator writes a
// supplement id, `desktop.mnemonic.<key>`, holding the marked text and
// carrying SUPPLEMENT_NOTE. QML asks for it through `Tr.m(key)` on Windows
// and Linux and for the plain id on macOS, which has no access keys.
//
// - en, de, es and fr mark the first occurrence of the letter in the text,
//   ignoring case, outside any `{name}` placeholder: `&Dashboard`,
//   `Ab&melden`, `A&bout {app}`.
// - zh and ja follow the Windows convention of a Latin letter in parentheses
//   after the text, `重放(&R)`. They take the English letter.
// - A literal `&` in the text is written `&&` ("&Account && data").
// - Letters are ASCII letters or digits, which every keyboard layout in the
//   six languages types with Alt.
//
// Every key needs a letter in all six languages, and a letter must be unique
// within the menu or dialog that shows the key. Those contexts are listed,
// and both rules checked, in crates/rowplay-viewmodel/tests/i18n_parity.rs,
// which reads the keys from this block's text as it reads
// DESKTOP_SUPPLEMENT's: one entry per line, its `{ … }` opening on that line.
// The de, es and fr letters were chosen without a native speaker; the pull
// request that adds a context lists them for review.
const ACCESS_KEY_PREFIX = "desktop.mnemonic.";
const SUFFIX_LANGUAGES = new Set(["zh", "ja"]);
const ACCESS_KEYS = new Map([
  // The Windows / Linux application menu (Main.qml).
  ["nav.dashboard", { en: "D", zh: "D", de: "D", es: "P", fr: "T", ja: "D" }],
  ["workoutList.search", { en: "S", zh: "S", de: "S", es: "B", fr: "R", ja: "S" }],
  ["pwa.reload", { en: "R", zh: "R", de: "N", es: "R", fr: "H", ja: "R" }],
  ["settings.title", { en: "A", zh: "A", de: "K", es: "C", fr: "C", ja: "A" }],
  ["nav.about", { en: "B", zh: "B", de: "B", es: "A", fr: "P", ja: "B" }],
  // The sidebar's sort menu (SidebarPanel.qml).
  ["workoutList.sortDate", { en: "D", zh: "D", de: "D", es: "F", fr: "D", ja: "D" }],
  ["workoutList.sortDistance", { en: "S", zh: "S", de: "S", es: "D", fr: "S", ja: "S" }],
  ["workoutList.sortTime", { en: "T", zh: "T", de: "Z", es: "T", fr: "T", ja: "T" }],
  ["workoutList.sortPace", { en: "P", zh: "P", de: "P", es: "R", fr: "A", ja: "P" }],
  ["workoutList.sortPower", { en: "W", zh: "W", de: "W", es: "P", fr: "P", ja: "W" }],
  // The logout confirmation (SettingsScreen.qml); without a token it deletes
  // the cached data (issue #188).
  ["auth.logout", { en: "L", zh: "L", de: "M", es: "S", fr: "S", ja: "L" }],
  ["settings.deleteAction", { en: "D", zh: "D", de: "D", es: "D", fr: "D", ja: "D" }],
  ["workoutList.compareCancel", { en: "C", zh: "C", de: "A", es: "C", fr: "A", ja: "C" }],
  // The About dialog (Main.qml).
  ["common.dismiss", { en: "D", zh: "D", de: "A", es: "C", fr: "F", ja: "D" }],
]);

/** Whether `id` is one the supplement declares: a DESKTOP_SUPPLEMENT id or an access id. */
function isSupplementId(id) {
  return (
    DESKTOP_SUPPLEMENT.has(id) ||
    (id.startsWith(ACCESS_KEY_PREFIX) && ACCESS_KEYS.has(id.slice(ACCESS_KEY_PREFIX.length)))
  );
}

/**
 * Marks `letter` in `text` as `language` writes an access key, never inside a
 * `{name}` placeholder, which the text's caller substitutes. Throws when it
 * cannot.
 */
function markAccessKey(language, text, letter) {
  if (typeof letter !== "string" || !/^[A-Za-z0-9]$/.test(letter)) {
    throw new Error(`the letter must be one ASCII letter or digit, got ${JSON.stringify(letter)}`);
  }
  const escaped = text.replaceAll("&", "&&");
  if (SUFFIX_LANGUAGES.has(language)) {
    return `${escaped}(&${letter.toUpperCase()})`;
  }
  const inPlaceholder = new Set();
  for (const match of escaped.matchAll(/\{[A-Za-z0-9_]+\}/g)) {
    for (let i = match.index; i < match.index + match[0].length; i += 1) inPlaceholder.add(i);
  }
  const wanted = letter.toLowerCase();
  for (let i = 0; i < escaped.length; i += 1) {
    if (!inPlaceholder.has(i) && escaped[i].toLowerCase() === wanted) {
      return `${escaped.slice(0, i)}&${escaped.slice(i)}`;
    }
  }
  throw new Error(`the letter ${letter} is not in ${JSON.stringify(text)} outside its placeholders`);
}

function parseArgs(argv) {
  const args = { check: false, locales: null, out: join(REPO, "i18n") };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--check") {
      args.check = true;
    } else if (arg === "--locales") {
      args.locales = resolve(argv[(i += 1)]);
    } else if (arg === "--out") {
      args.out = resolve(argv[(i += 1)]);
    } else {
      console.error(`unknown argument: ${arg}`);
      process.exit(2);
    }
  }
  args.locales ??= join(REPO, "reference", "rowplay", "src", "lib", "locales");
  return args;
}

/** Flattens a nested dictionary to dotted keys, preserving insertion order. */
function flatten(dict, prefix = "", out = new Map()) {
  for (const [key, value] of Object.entries(dict)) {
    const path = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "string") {
      out.set(path, value);
    } else if (value && typeof value === "object") {
      flatten(value, path, out);
    } else {
      throw new Error(`non-string leaf at ${path}: ${typeof value}`);
    }
  }
  return out;
}

function escapeXml(text) {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

/** Builds one Qt TS 2.1 document for `language` against the English keys. */
function buildTs(language, english, locale) {
  const lines = [
    '<?xml version="1.0" encoding="utf-8"?>',
    "<!DOCTYPE TS>",
    `<TS version="2.1" language="${language}">`,
    "<context>",
    "    <name></name>",
  ];
  let filled = 0;
  for (const [id, source] of english) {
    let translation = locale.get(id);
    if (translation === undefined) {
      // Web parity: missing keys fall back to the English value.
      translation = source;
      filled += 1;
    }
    lines.push(`    <message id="${escapeXml(id)}">`);
    lines.push(`        <source></source>`);
    lines.push(`        <oldsource>${escapeXml(source)}</oldsource>`);
    if (isSupplementId(id)) {
      lines.push(`        <extracomment>${escapeXml(SUPPLEMENT_NOTE)}</extracomment>`);
    }
    lines.push(`        <translation>${escapeXml(translation)}</translation>`);
    lines.push("    </message>");
  }
  lines.push("</context>", "</TS>", "");
  if (filled > 0) {
    console.warn(`${language}: filled ${filled} missing key(s) with English`);
  }
  return lines.join("\n");
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!existsSync(args.locales)) {
    console.error(
      `locale directory not found: ${args.locales}\n` +
        "check out the rowplay web app into reference/ (see AGENTS.md) or pass --locales",
    );
    process.exit(2);
  }

  // Refuse to read the default reference checkout at any commit but the
  // pin; an explicit --locales is a deliberate override that skips the
  // guard — loudly, so an override in a script or alias cannot pass
  // silently for a stale checkout.
  const reference = join(REPO, "reference", "rowplay");
  const defaultLocales = join(reference, "src", "lib", "locales");
  if (args.locales === defaultLocales) {
    let head;
    try {
      head = execFileSync("git", ["-C", reference, "rev-parse", "HEAD"], {
        encoding: "utf8",
      }).trim();
    } catch {
      head = "(not a git checkout)";
    }
    if (head !== PINNED_COMMIT) {
      console.error(
        `reference/rowplay is at ${head}, expected the pinned ${PINNED_COMMIT}.\n` +
          `Check out the pinned commit (docs/source-map.md) or update the pin in this script.`,
      );
      process.exit(1);
    }
  } else {
    console.error(
      `note: --locales ${args.locales} given; skipping the pinned-reference guard` +
        ` (expected ${defaultLocales} at ${PINNED_COMMIT} per docs/source-map.md).`,
    );
  }

  const dictionaries = new Map();
  for (const language of LANGUAGES) {
    const file = join(args.locales, `${language}.ts`);
    const module = await import(pathToFileURL(file).href);
    const dict = module[language];
    if (!dict) {
      console.error(`${file}: no named export \`${language}\``);
      process.exit(2);
    }
    dictionaries.set(language, flatten(dict));
  }

  const problems = supplementProblems(dictionaries.get("en"));
  if (problems.length > 0) {
    for (const problem of problems) console.error(`DESKTOP_SUPPLEMENT ${problem}`);
    process.exit(1);
  }
  // Each language takes its own value, or the English one (web fallback).
  for (const [id, values] of DESKTOP_SUPPLEMENT) {
    for (const [language, dict] of dictionaries) {
      dict.set(id, values[language] ?? values.en);
    }
  }

  const english = dictionaries.get("en");
  for (const [language, dict] of dictionaries) {
    if (language === "en") continue;
    for (const id of dict.keys()) {
      if (!english.has(id)) {
        console.error(`${language}: key not present in en: ${id}`);
        process.exit(1);
      }
    }
  }

  // Access keys for Windows and Linux (#104, ADR 0019): one id per marked
  // control, written after every web and supplement key so the existing ids
  // keep their order. macOS has no access keys and keeps the plain id.
  for (const [key, letters] of ACCESS_KEYS) {
    if (!english.has(key)) {
      console.error(`access key for ${key}: not a key in en`);
      process.exit(1);
    }
    const unknown = Object.keys(letters).filter((language) => !LANGUAGES.includes(language));
    if (unknown.length > 0) {
      console.error(`access key for ${key}: unknown language(s) ${unknown.join(", ")}`);
      process.exit(1);
    }
    for (const language of LANGUAGES) {
      const letter = letters[language];
      const dict = dictionaries.get(language);
      // A missing translation falls back to English (buildTs below), and
      // the letter has to be in the text the language actually shows.
      const text = dict.get(key) ?? english.get(key);
      try {
        dict.set(`${ACCESS_KEY_PREFIX}${key}`, markAccessKey(language, text, letter));
      } catch (error) {
        console.error(`${language}: access key for ${key}: ${error.message}`);
        process.exit(1);
      }
    }
  }

  const generated = new Map();
  for (const language of LANGUAGES) {
    generated.set(
      language,
      buildTs(language, english, dictionaries.get(language)),
    );
  }

  if (args.check) {
    let failed = false;
    for (const [language, text] of generated) {
      const path = join(args.out, `rowplay_${language}.ts`);
      if (!existsSync(path)) {
        console.error(`missing committed file: ${path}`);
        failed = true;
        continue;
      }
      if (readFileSync(path, "utf8") !== text) {
        console.error(`stale committed file: ${path} (rerun without --check)`);
        failed = true;
      }
    }
    const committed = existsSync(args.out)
      ? readdirSync(args.out).filter((f) => /^rowplay_.*\.ts$/.test(f))
      : [];
    for (const file of committed) {
      const language = file.slice("rowplay_".length, -".ts".length);
      if (!generated.has(language)) {
        console.error(`unexpected committed file: ${join(args.out, file)}`);
        failed = true;
      }
    }
    if (failed) process.exit(1);
    console.log(`--check ok: ${generated.size} locales, ${english.size} ids`);
    return;
  }

  mkdirSync(args.out, { recursive: true });
  for (const [language, text] of generated) {
    writeFileSync(join(args.out, `rowplay_${language}.ts`), text, "utf8");
  }
  console.log(
    `wrote ${generated.size} .ts files (${english.size} ids each) to ${args.out}`,
  );
}

await main();
