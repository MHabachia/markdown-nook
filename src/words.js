// Zahlen wie "8,90" und Wörter wie "E-Mail" zählen als ein Wort.
const WORD = /[\p{L}\p{N}]+(?:[-'’.,][\p{L}\p{N}]+)*/gu;

export function countWords(text) {
  return text.match(WORD)?.length ?? 0;
}
