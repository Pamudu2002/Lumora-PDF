import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useOrganizeStore } from "@/stores/organize";
import { InsertForm } from "./InsertForm";

export interface InsertDialogProps {
  doc: OpenDocument;
}

/** Asks where new pages go, and which ones, before inserting them. */
export function InsertDialog({ doc }: InsertDialogProps) {
  const { t } = useTranslation();
  const insertion = useOrganizeStore((s) => s.insertion);
  const setInsertion = useOrganizeStore((s) => s.setInsertion);
  if (!insertion) return null;
  const close = () => {
    setInsertion(null);
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) close();
      }}
      title={t(`insertPages.${insertion.kind}Title`)}
      flush
    >
      <InsertForm doc={doc} insertion={insertion} onClose={close} />
    </Dialog>
  );
}
