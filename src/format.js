/**
 * Formatierung als reine Textfunktionen. Jede liefert eine Änderung
 * `{ from, to, insert, selectFrom, selectTo }`.
 * Die Auswahl bezieht sich auf den Text nach der Änderung.
 * `table` braucht zusätzlich die Bezeichnung einer Spalte.
 */

const LINK_TARGET = "https://";
const HEADING = /^(#{1,6})\s+/;
const LIST_ITEM = /^(\s*)[-*+]\s+/;

export const formats = {
  heading: (text, start, end) => {
    const level = firstLine(text, start, end).match(HEADING)?.[1].length ?? 0;
    const prefix = level >= 3 ? "" : `${"#".repeat(level + 1)} `;
    return changeLines(text, start, end, (line) => prefix + line.replace(HEADING, ""));
  },
  bold: (text, start, end) => toggleMarker(text, start, end, "*", 2),
  italic: (text, start, end) => toggleMarker(text, start, end, "*", 1),
  code: (text, start, end) =>
    text.slice(start, end).includes("\n")
      ? codeBlock(text, start, end)
      : toggleMarker(text, start, end, "`", 1),
  list: (text, start, end) => {
    const lines = selectedLines(text, start, end).split("\n").filter((line) => line.trim());
    const isList = lines.length > 0 && lines.every((line) => LIST_ITEM.test(line));
    return changeLines(text, start, end, (line) => {
      if (isList) return line.replace(LIST_ITEM, "$1");
      return LIST_ITEM.test(line) ? line : `- ${line}`;
    });
  },
  link: (text, start, end) => {
    const selected = text.slice(start, end);
    if (/^(https?:\/\/|mailto:)\S+$/i.test(selected)) {
      return change(start, end, `[](${selected})`, start + 1, start + 1);
    }
    const target = start + selected.length + 3;
    return change(
      start,
      end,
      `[${selected}](${LINK_TARGET})`,
      selected ? target : start + 1,
      selected ? target + LINK_TARGET.length : start + 1,
    );
  },
  table: (text, start, end, column) => {
    const table = `| ${column} 1 | ${column} 2 |\n| --- | --- |\n|  |  |`;
    const position = lineEnd(text, end);
    const before = text.slice(0, position);
    const gap = before === "" || before.endsWith("\n\n") ? "" : before.endsWith("\n") ? "\n" : "\n\n";
    const after = text.slice(position).startsWith("\n\n") || position === text.length ? "\n" : "\n\n";
    const cell = position + gap.length + 2;
    return change(position, position, gap + table + after, cell, cell + `${column} 1`.length);
  },
};

function change(from, to, insert, selectFrom, selectTo) {
  return { from, to, insert, selectFrom, selectTo };
}

function toggleMarker(text, start, end, character, length) {
  // Leerraum am Rand gehört nicht zur Auswahl, "** fett **" wäre kein gültiges Markdown.
  while (start < end && /\s/.test(text[start])) start += 1;
  while (end > start && /\s/.test(text[end - 1])) end -= 1;
  // Mit ausgewählte Zeichen wie in "**fett**" zählen als Umrandung.
  while (end - start > 2 && text[start] === character && text[end - 1] === character) {
    start += 1;
    end -= 1;
  }

  let surrounding = 0;
  while (
    text[start - surrounding - 1] === character &&
    text[end + surrounding] === character
  ) {
    surrounding += 1;
  }
  // Bei Sternen heißt 1 kursiv, 2 fett und 3 beides.
  const isActive = length === 2 ? surrounding >= 2 : surrounding % 2 === 1;
  const selected = text.slice(start, end);
  if (isActive) {
    const from = start - length;
    return change(from, end + length, selected, from, from + selected.length);
  }
  const marker = character.repeat(length);
  const from = start + length;
  return change(start, end, marker + selected + marker, from, from + selected.length);
}

function codeBlock(text, start, end) {
  const from = lineStart(text, start);
  const to = lineEnd(text, end);
  const insert = `\`\`\`\n${text.slice(from, to)}\n\`\`\``;
  return change(from, to, insert, from + 4, from + insert.length - 4);
}

function changeLines(text, start, end, convert) {
  const from = lineStart(text, start);
  const to = lineEnd(text, end);
  const lines = text.slice(from, to).split("\n");
  const insert = lines
    .map((line) => (line.trim() || lines.length === 1 ? convert(line) : line))
    .join("\n");
  const last = from + insert.length;
  // Eine einzelne Schreibmarke bleibt am Zeilenende, damit man gleich weiterschreiben kann.
  return change(from, to, insert, start === end ? last : from, last);
}

function firstLine(text, start, end) {
  return selectedLines(text, start, end).split("\n").find((line) => line.trim()) ?? "";
}

function selectedLines(text, start, end) {
  return text.slice(lineStart(text, start), lineEnd(text, end));
}

function lineStart(text, position) {
  return position === 0 ? 0 : text.lastIndexOf("\n", position - 1) + 1;
}

function lineEnd(text, position) {
  const index = text.indexOf("\n", position);
  return index === -1 ? text.length : index;
}
