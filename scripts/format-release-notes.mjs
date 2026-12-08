#!/usr/bin/env node
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const FALLBACK = 'See the assets below to download and install TokenTray.';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

const EN_LABELS = { added: 'Added', changed: 'Changed', fixed: 'Fixed', removed: 'Removed' };
const KO_LABELS = { added: '추가', changed: '변경', fixed: '수정', removed: '삭제' };
const TYPE_ORDER = ['added', 'changed', 'fixed', 'removed'];

function resolveVersion() {
  const arg = process.argv[2];
  if (typeof arg === 'string' && arg.trim() !== '') return arg.trim().replace(/^v/i, '');
  const pkg = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8'));
  return String(pkg.version ?? '').replace(/^v/i, '');
}

function renderSection(heading, lang, release, labels) {
  const lines = [`## ${heading}`, '', String(release.summary?.[lang] ?? '').trim()];
  const groups = new Map();
  for (const change of Array.isArray(release.changes) ? release.changes : []) {
    const text = change?.[lang];
    if (typeof text !== 'string' || text.trim() === '') continue;
    const type = String(change?.type ?? '').toLowerCase();
    if (!groups.has(type)) groups.set(type, []);
    groups.get(type).push(text.trim());
  }
  const ordered = [
    ...TYPE_ORDER.filter((type) => groups.has(type)),
    ...[...groups.keys()].filter((type) => !TYPE_ORDER.includes(type)),
  ];
  for (const type of ordered) {
    lines.push('', `**${labels[type] ?? type}**`, '');
    for (const item of groups.get(type)) lines.push(`- ${item}`);
  }
  return lines;
}

function buildNotes(version) {
  const changelog = JSON.parse(readFileSync(join(ROOT, 'CHANGELOG.json'), 'utf8'));
  const release = (Array.isArray(changelog.releases) ? changelog.releases : [])
    .find((entry) => entry && entry.version === version);
  if (!release) return FALLBACK;
  return [
    ...renderSection('English', 'en', release, EN_LABELS),
    '',
    ...renderSection('한국어', 'ko', release, KO_LABELS),
    '',
    '---',
    '',
    FALLBACK,
  ].join('\n');
}

try {
  process.stdout.write(`${buildNotes(resolveVersion())}\n`);
} catch {
  process.stdout.write(`${FALLBACK}\n`);
}
