// Filtering and grouping of the comments list.
import { nameOfKind, type StyledTool } from "@/features/annotate/tools";
import type { Comment } from "@/lib/ipc";

export type CommentGrouping = "page" | "author" | "type";
export type CommentType = StyledTool | "other";
/** "open" is anything without a status. */
export type StatusFilter = "all" | "open" | "Accepted" | "Rejected" | "Completed" | "Cancelled";

export interface CommentFilter {
  query: string;
  type: CommentType | "all";
  status: StatusFilter;
}

export const NO_FILTER: CommentFilter = { query: "", type: "all", status: "all" };

export interface CommentGroup {
  /** The page index, author name or type the comments share. */
  key: string;
  comments: Comment[];
}

export function typeOf(comment: Comment): CommentType {
  return nameOfKind(comment.annotation.kind);
}

/** Whether a comment, its quote, author or one of its replies has the searched text. */
function hasQuery({ annotation, quote, replies }: Comment, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  const texts = [quote, ...[annotation, ...replies].flatMap((a) => [a.contents, a.author ?? ""])];
  return texts.some((text) => text.toLowerCase().includes(wanted));
}

export function filterComments(comments: Comment[], filter: CommentFilter): Comment[] {
  return comments.filter(
    (c) =>
      (filter.type === "all" || typeOf(c) === filter.type) &&
      (filter.status === "all" ||
        (filter.status === "open" ? c.status === null : c.status === filter.status)) &&
      hasQuery(c, filter.query),
  );
}

/** Comments that share a page, author or type, in the order they come in the document. */
export function groupComments(comments: Comment[], by: CommentGrouping): CommentGroup[] {
  const groups = new Map<string, Comment[]>();
  for (const comment of comments) {
    const { page, author } = comment.annotation;
    const key =
      by === "page" ? String(page) : by === "author" ? (author ?? "").trim() : typeOf(comment);
    groups.set(key, [...(groups.get(key) ?? []), comment]);
  }
  const list = [...groups].map(([key, items]) => ({ key, comments: items }));
  // Authors by name; comments without one come last.
  if (by === "author") {
    list.sort((a, b) =>
      a.key === "" || b.key === "" ? b.key.length - a.key.length : a.key.localeCompare(b.key),
    );
  }
  return list;
}
