import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Notice, type NoticeTone } from "@/components/ui/Notice";
import { isFillable } from "@/lib/formFields";
import { useFormsStore } from "@/stores/forms";
import { useUiStore } from "@/stores/ui";

/** What there is to know about the document's form, above its pages. */
export function FormNotices({ docId }: { docId: number }) {
  const { t } = useTranslation();
  const form = useFormsStore((s) => s.forms[docId]);
  const designing = useFormsStore((s) => s.designing);
  const seen = useFormsStore((s) => s.noticesSeen[docId] ?? false);
  const hideNotice = useFormsStore((s) => s.hideNotice);
  const hintSeen = useUiStore((s) => s.formHintSeen);
  const hideHint = useUiStore((s) => s.hideFormHint);
  if (!form) return null;

  const notice = (tone: NoticeTone, text: ReactNode, close: () => void) => (
    <Notice
      tone={tone}
      action={
        <Button size="sm" variant="ghost" onClick={close}>
          {t("forms.gotIt")}
        </Button>
      }
    >
      {text}
    </Notice>
  );
  const closeNotice = () => {
    hideNotice(docId);
  };
  const problem = form.xfaOnly ? "forms.xfa" : form.needsScripts ? "forms.scripts" : null;
  const warning = problem && !seen ? notice("warning", t(problem), closeNotice) : null;
  const hint =
    !hintSeen && !designing && !form.xfaOnly && form.fields.some(isFillable)
      ? notice("info", t("forms.hint"), hideHint)
      : null;
  if (!warning && !hint) return null;
  return (
    <div className="flex flex-none flex-col items-center gap-2 bg-canvas px-4 pt-3 *:w-full *:max-w-[640px]">
      {hint}
      {warning}
    </div>
  );
}
