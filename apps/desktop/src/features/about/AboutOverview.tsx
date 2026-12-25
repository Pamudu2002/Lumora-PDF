import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import type { AboutPage } from "./AboutDialog";

export interface AboutOverviewProps {
  onPageChange: (page: AboutPage) => void;
}

/** The name, version and promises of Lumora PDF. */
export function AboutOverview({ onPageChange }: AboutOverviewProps) {
  const { t } = useTranslation();
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => undefined);
  }, []);
  return (
    <div className="flex flex-col items-start gap-3">
      <p className="m-0 font-display text-display leading-none font-medium text-ink">
        Lumora <span className="text-ink-muted">PDF</span>
      </p>
      <p className="m-0 text-body text-ink-muted select-text">
        {version === null ? "\u00a0" : t("about.version", { version })}
      </p>
      <p className="m-0 text-body text-ink">{t("about.promise")}</p>
      <div className="mt-1 flex gap-2">
        <Button
          onClick={() => {
            onPageChange("privacy");
          }}
        >
          {t("about.privacy")}
        </Button>
        <Button
          onClick={() => {
            onPageChange("licenses");
          }}
        >
          {t("about.licenses")}
        </Button>
      </div>
    </div>
  );
}
