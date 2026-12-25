import { FoldVertical, LayoutGrid, Merge } from "lucide-react";
import { useTranslation } from "react-i18next";
import { startMerge } from "@/features/merge/startMerge";
import { useAnnotateStore } from "@/stores/annotate";
import { useDialogStore } from "@/stores/dialogs";
import { openFileDialog } from "./openFileDialog";

const ICON = { size: 18, strokeWidth: 1.75, "aria-hidden": true } as const;

/** Opens a file in the page grid, then does something there. */
async function organizeFile(then?: () => void): Promise<void> {
  if (!(await openFileDialog())) return;
  useAnnotateStore.getState().setGroup("organize");
  then?.();
}

/** Cards on the home screen for tasks that start with a file. */
export function QuickTools() {
  const { t } = useTranslation();
  const tools = [
    {
      title: t("home.mergeTitle"),
      hint: t("home.mergeHint"),
      icon: <Merge {...ICON} />,
      start: () => {
        startMerge([]);
      },
    },
    {
      title: t("home.organizeTitle"),
      hint: t("home.organizeHint"),
      icon: <LayoutGrid {...ICON} />,
      start: () => void organizeFile(),
    },
    {
      title: t("home.compressTitle"),
      hint: t("home.compressHint"),
      icon: <FoldVertical {...ICON} />,
      start: () =>
        void organizeFile(() => {
          useDialogStore.getState().show("compress");
        }),
    },
  ];
  return (
    <section aria-label={t("home.tools")} className="grid grid-cols-3 gap-3">
      {tools.map(({ title, hint, icon, start }) => (
        <button
          key={title}
          type="button"
          onClick={start}
          className="flex min-h-29 cursor-pointer flex-col items-start gap-2 rounded-lg border border-line bg-surface p-3.5 text-left transition-colors duration-[120ms] hover:border-line-strong hover:bg-surface-sunken"
        >
          <span className="text-brand">{icon}</span>
          <span className="text-body font-semibold text-ink">{title}</span>
          <span className="text-caption text-ink-muted">{hint}</span>
        </button>
      ))}
    </section>
  );
}
