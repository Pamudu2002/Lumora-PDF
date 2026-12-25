import { describe, expect, it } from "vitest";
import type { Annotation, Comment } from "@/lib/ipc";
import { NO_FILTER, filterComments, groupComments } from "./commentList";

function comment(
  id: string,
  annotation: Partial<Annotation> = {},
  rest: Partial<Comment> = {},
): Comment {
  return {
    annotation: {
      id,
      page: 0,
      kind: { type: "note", icon: "Comment" },
      rect: { x: 0, y: 0, width: 24, height: 24 },
      color: null,
      opacity: 1,
      contents: "",
      author: null,
      modified: null,
      replyTo: null,
      state: null,
      editable: true,
      ...annotation,
    },
    quote: "",
    replies: [],
    status: null,
    ...rest,
  };
}

const reply = comment("r", { contents: "Agreed", author: "Bo" }).annotation;
const comments = [
  comment("a", { author: "Cleo", contents: "Check the total" }),
  comment(
    "b",
    { page: 1, kind: { type: "markup", style: "highlight", rects: [] } },
    { quote: "Net income", status: "Accepted" },
  ),
  comment("c", { page: 1, author: "Ana" }, { replies: [reply] }),
];
const ids = (list: Comment[]) => list.map((c) => c.annotation.id);

describe("filterComments", () => {
  it("searches text, quotes, authors and replies, ignoring case", () => {
    const find = (query: string) => ids(filterComments(comments, { ...NO_FILTER, query }));
    expect(find("TOTAL")).toEqual(["a"]);
    expect(find("net inc")).toEqual(["b"]);
    expect(find("ana")).toEqual(["c"]);
    expect(find("agreed")).toEqual(["c"]);
    expect(find(" ")).toEqual(["a", "b", "c"]);
  });

  it("filters by type and status", () => {
    expect(ids(filterComments(comments, { ...NO_FILTER, type: "highlight" }))).toEqual(["b"]);
    expect(ids(filterComments(comments, { ...NO_FILTER, status: "Accepted" }))).toEqual(["b"]);
    expect(ids(filterComments(comments, { ...NO_FILTER, status: "open" }))).toEqual(["a", "c"]);
  });
});

describe("groupComments", () => {
  const groups = (by: "page" | "author" | "type") =>
    groupComments(comments, by).map((g) => [g.key, ids(g.comments)]);

  it("groups by page, author and type", () => {
    expect(groups("page")).toEqual([
      ["0", ["a"]],
      ["1", ["b", "c"]],
    ]);
    expect(groups("author")).toEqual([
      ["Ana", ["c"]],
      ["Cleo", ["a"]],
      ["", ["b"]],
    ]);
    expect(groups("type")).toEqual([
      ["note", ["a", "c"]],
      ["highlight", ["b"]],
    ]);
  });
});
