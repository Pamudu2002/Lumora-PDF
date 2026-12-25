import { useEffect, useRef, type RefObject } from "react";

/**
 * Calls `commit` when a field that is being typed in goes away without losing the focus first,
 * e.g. because its page scrolled out of view.
 */
export function useCommitOnLeave(field: RefObject<HTMLElement | null>, commit: () => void) {
  const latest = useRef(commit);
  useEffect(() => {
    latest.current = commit;
  });
  useEffect(() => {
    const element = field.current;
    return () => {
      // React runs effects twice in development; the field is still there then.
      queueMicrotask(() => {
        if (!element?.isConnected) latest.current();
      });
    };
  }, [field]);
}
