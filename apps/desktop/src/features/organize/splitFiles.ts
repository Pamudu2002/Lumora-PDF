import { i18n } from "@/i18n";
import type { SplitFile, SplitGroup } from "@/lib/ipc";
import { pageRanges } from "./selection";

/** The files of a split with their names: the bookmark they start at, or their pages. */
export function nameSplitFiles(groups: readonly SplitGroup[], document: string): SplitFile[] {
  const titled = groups.some((group) => group.title !== null);
  return groups.map(({ pages, title }) => {
    if (title !== null && title.trim() !== "") return { pages, name: title.trim() };
    // Pages in front of the first bookmark.
    if (titled) return { pages, name: i18n.t("split.start", { name: document }) };
    const count = pages.length;
    return {
      pages,
      name: i18n.t("split.pagesOf", { count, name: document, pages: pageRanges(pages) }),
    };
  });
}
