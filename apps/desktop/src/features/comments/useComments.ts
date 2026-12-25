import { useEffect, useState } from "react";
import { getComments, type Comment, type OpenDocument } from "@/lib/ipc";

/** The comments of a document, read again after every change. Null while they load. */
export function useComments(doc: OpenDocument): { comments: Comment[] | null; failed: boolean } {
  const { id, revision } = doc;
  const [comments, setComments] = useState<Comment[] | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let cancelled = false;
    getComments(id)
      .then((loaded) => {
        if (cancelled) return;
        setComments(loaded);
        setFailed(false);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [id, revision]);
  return { comments, failed };
}
