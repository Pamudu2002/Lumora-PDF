// Finding commands by typing parts of their names.

function plain(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** How well a label fits the words typed; null when it doesn't. Lower is better. */
function rank(label: string, words: readonly string[]): number | null {
  const parts = plain(label).split(/[^\p{L}\p{N}]+/u);
  let total = 0;
  for (const word of words) {
    const starts = parts.findIndex((part) => part.startsWith(word));
    if (starts >= 0) total += starts;
    else if (plain(label).includes(word)) total += 20;
    else return null;
  }
  return total;
}

/** The items whose label has every word of `query`, best first. */
export function searchCommands<T extends { label: string }>(
  items: readonly T[],
  query: string,
): T[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  return items
    .map((item, index) => ({ item, index, score: rank(item.label, words) }))
    .filter((found): found is { item: T; index: number; score: number } => found.score !== null)
    .sort((a, b) => a.score - b.score || a.index - b.index)
    .map(({ item }) => item);
}
