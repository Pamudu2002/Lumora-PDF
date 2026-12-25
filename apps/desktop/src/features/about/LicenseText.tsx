import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

/** Written by scripts/generate-notices.mjs before the app is built. */
const LICENSES_URL = "/licenses.txt";

/** The licenses of the software Lumora is built with. */
export function LicenseText() {
  const { t } = useTranslation();
  const [text, setText] = useState<string | null>(null);
  const [missing, setMissing] = useState(false);
  useEffect(() => {
    let cancelled = false;
    fetch(LICENSES_URL)
      .then(async (response) => {
        // The development server answers with the app's page when the file wasn't generated.
        const isText = response.headers.get("Content-Type")?.startsWith("text/plain") ?? false;
        if (!response.ok || !isText) throw new Error("not generated");
        const loaded = await response.text();
        if (!cancelled) setText(loaded);
      })
      .catch(() => {
        if (!cancelled) setMissing(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  if (missing) return <p className="m-0 text-body text-ink-muted">{t("about.noLicenses")}</p>;
  return (
    <pre
      tabIndex={0}
      aria-label={t("about.licenses")}
      aria-busy={text === null}
      className="m-0 h-[50vh] overflow-auto rounded-md bg-surface-sunken p-3 font-mono text-caption whitespace-pre-wrap text-ink select-text"
    >
      {text}
    </pre>
  );
}
