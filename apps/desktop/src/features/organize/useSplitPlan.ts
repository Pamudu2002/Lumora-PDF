import { useEffect, useState } from "react";
import { planSplit, type OpenDocument, type SplitBy, type SplitGroup } from "@/lib/ipc";

/** How long typing must pause before the files are worked out. */
const PLAN_DELAY_MS = 250;

/**
 * The files a split would make: null while they are worked out, and none when that isn't possible.
 */
export function useSplitPlan(doc: OpenDocument, by: SplitBy | null): SplitGroup[] | null {
  const key = by ? `${doc.id}:${doc.revision}:${JSON.stringify(by)}` : null;
  const [plan, setPlan] = useState<{ key: string; groups: SplitGroup[] } | null>(null);
  useEffect(() => {
    if (!by || key === null) return undefined;
    let cancelled = false;
    const show = (groups: SplitGroup[]) => {
      if (!cancelled) setPlan({ key, groups });
    };
    const timer = setTimeout(() => {
      planSplit(doc.id, by)
        .then(show)
        .catch(() => {
          show([]);
        });
    }, PLAN_DELAY_MS);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key stands for doc and by
  }, [key]);
  if (key === null) return [];
  return plan?.key === key ? plan.groups : null;
}
