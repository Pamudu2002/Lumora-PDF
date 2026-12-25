import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import { useDialogStore } from "@/stores/dialogs";
import { MergeForm } from "./MergeForm";

/** Puts several PDFs and pictures together as one new file. */
export function MergeDialog() {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "merge");
  const hide = useDialogStore((s) => s.hide);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("merge.title")}
      description={t("merge.description")}
      size="lg"
      flush
    >
      <MergeForm onClose={hide} />
    </Dialog>
  );
}
