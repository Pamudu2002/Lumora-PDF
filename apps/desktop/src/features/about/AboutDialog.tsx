import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useDialogStore } from "@/stores/dialogs";
import { AboutOverview } from "./AboutOverview";
import { LicenseText } from "./LicenseText";
import { PrivacyText } from "./PrivacyText";

export type AboutPage = "overview" | "privacy" | "licenses";

/** The version, what Lumora does with files and data, and the software it is built with. */
export function AboutDialog() {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "about");
  const hide = useDialogStore((s) => s.hide);
  const [page, setPage] = useState<AboutPage>("overview");

  const close = () => {
    hide();
    setPage("overview");
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) close();
      }}
      title={page === "overview" ? t("about.title") : t(`about.${page}`)}
      size={page === "overview" ? "md" : "lg"}
      footer={
        <>
          {page === "overview" ? null : (
            <Button
              onClick={() => {
                setPage("overview");
              }}
            >
              {t("about.back")}
            </Button>
          )}
          <Button variant="primary" onClick={close}>
            {t("about.close")}
          </Button>
        </>
      }
    >
      {page === "overview" ? <AboutOverview onPageChange={setPage} /> : null}
      {page === "privacy" ? <PrivacyText /> : null}
      {page === "licenses" ? <LicenseText /> : null}
    </Dialog>
  );
}
