// Vérifie fr.json et en.json : mêmes clés, aucun texte vide, mêmes variables ({{count}}…), aucune clé écrite deux fois.
import { readFileSync } from "node:fs";

const read = (lang) => readFileSync(new URL(`../src/locales/${lang}.json`, import.meta.url), "utf8");
const entries = (obj, prefix = "") =>
  Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "object" && v !== null ? entries(v, `${prefix}${k}.`) : [[`${prefix}${k}`, v]],
  );
const variables = (text) => [...new Set(text.match(/{{\w+}}/g) ?? [])].sort().join(" ");

const texts = { fr: read("fr"), en: read("en") };
const fr = new Map(entries(JSON.parse(texts.fr)));
const en = new Map(entries(JSON.parse(texts.en)));
const problems = [];

for (const [lang, own, other] of [["fr", fr, en], ["en", en, fr]]) {
  for (const key of other.keys()) if (!own.has(key)) problems.push(`${lang}.json : clé absente ${key}`);
  for (const [key, text] of own) if (!text.trim()) problems.push(`${lang}.json : texte vide ${key}`);
  // JSON.parse ne garde que la dernière d'une clé répétée : on compte donc les lignes.
  const written = texts[lang].split("\n").filter((line) => /^\s*"[^"]+": "/.test(line)).length;
  if (written !== own.size) problems.push(`${lang}.json : ${written - own.size} clé(s) écrite(s) deux fois`);
}
for (const [key, text] of fr) {
  if (en.has(key) && variables(text) !== variables(en.get(key))) problems.push(`variables différentes : ${key}`);
}

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`i18n OK : ${fr.size} clés dans chaque langue.`);
