import { complete, useAnnotateStore } from "@/stores/annotate";
import type { Annotation } from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import { useViewerStore } from "@/stores/viewer";

/** The review states a comment can be given; "None" takes the state away. */
export type ReviewState = "Accepted" | "Rejected" | "Completed" | "None";

async function answer(docId: number, to: Annotation, contents: string, state: ReviewState | null) {
  const annotation = complete({
    kind: { type: "note", icon: "Comment" },
    color: MARK_COLOR_VALUES.yellow,
    contents,
    replyTo: to.id,
    state,
  });
  await useAnnotateStore.getState().edit(docId, [{ type: "add", page: to.page, annotation }]);
}

export async function replyTo(docId: number, to: Annotation, text: string): Promise<void> {
  const contents = text.trim();
  if (contents !== "") await answer(docId, to, contents, null);
}

export async function setStatus(docId: number, to: Annotation, state: ReviewState): Promise<void> {
  await answer(docId, to, "", state);
}

/** Shows an annotation on its page and selects it. */
export function goToAnnotation(docId: number, { id, page, rect }: Annotation): void {
  const { setTool, select } = useAnnotateStore.getState();
  setTool(null);
  select({ docId, page, id });
  const at = { x: rect.x + rect.width / 2, y: rect.y, ifHidden: true };
  useViewerStore.getState().goToPage(docId, page, at);
}
