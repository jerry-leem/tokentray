import { type ReactNode } from "react";

/**
 * Reorders release notes so the `## 한국어` section comes before
 * `## English`. The leading preamble and the trailing horizontal-rule
 * footer (`---` and everything after it) are preserved in place.
 */
export function prioritizeKoreanSection(markdown: string): string {
  const text = markdown.replace(/\r\n/g, "\n");
  const lines = text.split("\n");

  const koIdx = lines.findIndex((l) => l.trim() === "## 한국어");
  const enIdx = lines.findIndex((l) => l.trim() === "## English");
  if (koIdx === -1 || enIdx === -1 || koIdx < enIdx) return text;

  // Preamble: everything before the first `## ` heading.
  const firstHeading = lines.findIndex((l) => l.startsWith("## "));
  const preamble = lines.slice(0, firstHeading);

  // Footer: the `---` rule and everything after it.
  const hrIdx = lines.findIndex((l) => l.trim() === "---");
  const footer = hrIdx === -1 ? [] : lines.slice(hrIdx);
  const bodyEnd = hrIdx === -1 ? lines.length : hrIdx;

  // Split the body into `## ` sections.
  const sections: { heading: string; lines: string[] }[] = [];
  let current: { heading: string; lines: string[] } | null = null;
  for (let i = firstHeading; i < bodyEnd; i++) {
    const line = lines[i];
    if (line.startsWith("## ")) {
      if (current) sections.push(current);
      current = { heading: line.trim(), lines: [line] };
    } else if (current) {
      current.lines.push(line);
    }
  }
  if (current) sections.push(current);

  // Move the Korean section right before the English section.
  const ko = sections.find((s) => s.heading === "## 한국어");
  const en = sections.find((s) => s.heading === "## English");
  if (!ko || !en) return text;
  // Move ko ahead of en, keeping both and preserving other sections.
  const ordered: typeof sections = [];
  for (const s of sections) {
    if (s === ko) continue; // drop ko from its original slot
    if (s === en) ordered.push(ko); // insert ko just before en
    ordered.push(s);
  }

  const body = ordered.flatMap((s) => s.lines);
  return [...preamble, ...body, ...footer].join("\n");
}

const INLINE_RE =
  /(`[^`]+`)|(\*\*[^*]+\*\*)|(\*[^*]+\*)|(\[[^\]]+\]\((https?:\/\/[^)\s]+)\))/;

function renderInline(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  let rest = text;
  let key = 0;
  while (rest.length > 0) {
    const m = rest.match(INLINE_RE);
    if (!m || m.index === undefined) {
      nodes.push(rest);
      break;
    }
    if (m.index > 0) nodes.push(rest.slice(0, m.index));
    const token = m[0];
    if (token.startsWith("`")) {
      nodes.push(
        <code
          key={key++}
          className="rounded bg-slate-800 px-1 py-0.5 font-mono text-[11px] text-amber-300"
        >
          {token.slice(1, -1)}
        </code>,
      );
    } else if (token.startsWith("**")) {
      nodes.push(
        <strong key={key++} className="font-semibold text-slate-100">
          {renderInline(token.slice(2, -2))}
        </strong>,
      );
    } else if (token.startsWith("*")) {
      nodes.push(
        <em key={key++} className="italic">
          {renderInline(token.slice(1, -1))}
        </em>,
      );
    } else {
      nodes.push(
        <a
          key={key++}
          href={m[5]}
          target="_blank"
          rel="noreferrer"
          className="text-amber-400 underline hover:text-amber-300"
        >
          {m[4].slice(1, m[4].indexOf("]"))}
        </a>,
      );
    }
    rest = rest.slice(m.index + token.length);
  }
  return nodes;
}

const HR_RE = /^(-{3,}|\*{3,}|_{3,})$/;

function isBlockStart(trimmed: string): boolean {
  return (
    trimmed === "" ||
    HR_RE.test(trimmed) ||
    /^#{1,3} /.test(trimmed) ||
    /^[-*] /.test(trimmed) ||
    /^\d+\. /.test(trimmed)
  );
}

function parseBlocks(markdown: string): ReactNode[] {
  const lines = markdown.split("\n");
  const nodes: ReactNode[] = [];
  let i = 0;
  let key = 0;

  while (i < lines.length) {
    const trimmed = lines[i].trim();
    if (trimmed === "") {
      i++;
      continue;
    }

    if (HR_RE.test(trimmed)) {
      nodes.push(<hr key={key++} className="my-2.5 border-slate-800" />);
      i++;
      continue;
    }

    const heading = trimmed.match(/^(#{1,3}) (.+)$/);
    if (heading) {
      const level = heading[1].length;
      const cls =
        level === 1
          ? "text-sm font-semibold text-slate-100 mt-3 first:mt-0 mb-1"
          : level === 2
            ? "text-xs font-semibold text-slate-100 mt-3 first:mt-0 mb-1"
            : "text-xs font-semibold text-slate-200 mt-2 first:mt-0 mb-1";
      const Tag = (level === 1 ? "h2" : level === 2 ? "h3" : "h4") as
        | "h2"
        | "h3"
        | "h4";
      nodes.push(
        <Tag key={key++} className={cls}>
          {renderInline(heading[2])}
        </Tag>,
      );
      i++;
      continue;
    }

    if (/^[-*] /.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*] /.test(lines[i].trim())) {
        items.push(lines[i].trim().slice(2));
        i++;
      }
      nodes.push(
        <ul key={key++} className="my-1.5 list-disc space-y-1 pl-4">
          {items.map((item, j) => (
            <li key={j}>{renderInline(item)}</li>
          ))}
        </ul>,
      );
      continue;
    }

    if (/^\d+\. /.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\. /.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s*/, ""));
        i++;
      }
      nodes.push(
        <ol key={key++} className="my-1.5 list-decimal space-y-1 pl-4">
          {items.map((item, j) => (
            <li key={j}>{renderInline(item)}</li>
          ))}
        </ol>,
      );
      continue;
    }

    const para: string[] = [];
    while (i < lines.length && !isBlockStart(lines[i].trim())) {
      para.push(lines[i].trim());
      i++;
    }
    nodes.push(
      <p key={key++} className="my-1 leading-relaxed">
        {renderInline(para.join(" "))}
      </p>,
    );
  }

  return nodes;
}

export default function ReleaseNotesMarkdown({ notes }: { notes: string }) {
  return <div>{parseBlocks(prioritizeKoreanSection(notes))}</div>;
}