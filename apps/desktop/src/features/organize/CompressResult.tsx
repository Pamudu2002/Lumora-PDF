import { useTranslation } from "react-i18next";
import { Notice } from "@/components/ui/Notice";
import { formatFileSize } from "@/lib/format";
import type { Compressed } from "@/lib/ipc";

export interface CompressResultProps {
  result: Compressed;
}

/** The size before and after compressing, and what made the difference. */
export function CompressResult({ result }: CompressResultProps) {
  const { t, i18n } = useTranslation();
  const { before, after, pictures, fonts, signatures } = result;
  if (after >= before) return <Notice tone="info">{t("compress.noGain")}</Notice>;
  const percent = Math.max(1, Math.round((1 - after / before) * 100));
  const sizes = [
    { label: t("compress.before"), bytes: before },
    { label: t("compress.after"), bytes: after },
  ];
  return (
    <div role="status" className="flex flex-col gap-4">
      <div className="flex items-end gap-6">
        {sizes.map(({ label, bytes }) => (
          <div key={label} className="flex flex-col">
            <span className="text-label text-ink-muted">{label}</span>
            <span className="text-title-lg font-semibold tabular-nums">
              {formatFileSize(bytes, i18n.language)}
            </span>
          </div>
        ))}
        <span className="mb-1 rounded-pill bg-success-soft px-2.5 py-0.5 text-label font-semibold text-success">
          {t("compress.saved", { percent })}
        </span>
      </div>
      <ul className="m-0 flex flex-col list-none gap-1 p-0 text-body text-ink-muted">
        {pictures > 0 ? <li>{t("compress.pictures", { count: pictures })}</li> : null}
        {fonts > 0 ? <li>{t("compress.fonts", { count: fonts })}</li> : null}
        <li>{t("compress.cleaned")}</li>
        {signatures > 0 ? <li>{t("compress.signatures", { count: signatures })}</li> : null}
      </ul>
    </div>
  );
}
