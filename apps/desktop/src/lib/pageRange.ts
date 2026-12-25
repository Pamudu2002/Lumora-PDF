// Reading pages the way people write them: "1-5, 8, 10-12", counting from 1.

/**
 * The pages of each part of a list such as "1-5, 8", as zero-based indexes. Returns null if any
 * part is not a page or range inside 1..pageCount, or if there are none.
 */
export function parsePageGroups(text: string, pageCount: number): number[][] | null {
  const groups: number[][] = [];
  const parts = text
    .split(/[,;]/)
    .map((p) => p.trim())
    .filter((p) => p !== "");
  for (const part of parts) {
    const match = /^(\d+)\s*(?:[-–]\s*(\d+))?$/.exec(part);
    if (!match?.[1]) return null;
    const first = Number(match[1]);
    const last = match[2] === undefined ? first : Number(match[2]);
    if (first < 1 || last < first || last > pageCount) return null;
    groups.push(Array.from({ length: last - first + 1 }, (_, i) => first - 1 + i));
  }
  return groups.length > 0 ? groups : null;
}

/** All pages of such a list in the order given, without repeats; null if it isn't valid. */
export function parsePageRange(text: string, pageCount: number): number[] | null {
  const groups = parsePageGroups(text, pageCount);
  return groups && [...new Set(groups.flat())];
}
