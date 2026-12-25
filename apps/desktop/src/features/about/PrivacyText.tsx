import { useTranslation } from "react-i18next";

const TOPICS = ["files", "stored", "network", "logs"] as const;

/** What Lumora does with files and data. The same text as docs/PRIVACY.md, readable offline. */
export function PrivacyText() {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-4 select-text">
      {TOPICS.map((topic) => (
        <section key={topic} className="flex flex-col gap-1">
          <h3 className="m-0 text-body font-semibold text-ink">{t(`privacy.${topic}Title`)}</h3>
          <p className="m-0 text-body text-ink-muted">{t(`privacy.${topic}`)}</p>
        </section>
      ))}
    </div>
  );
}
