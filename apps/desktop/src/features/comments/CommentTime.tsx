import { useTranslation } from "react-i18next";
import { openedWhen } from "@/lib/format";

/** When a comment was written: the time for today, otherwise the day. */
export function CommentTime({ modified }: { modified: string | null }) {
  const { t, i18n } = useTranslation();
  const ms = modified === null ? NaN : Date.parse(modified);
  if (Number.isNaN(ms)) return null;
  const when = openedWhen(ms, new Date(), i18n.language);
  return (
    <time dateTime={modified ?? undefined} className="flex-none text-caption text-ink-muted">
      {when.kind === "today" ? when.time : when.kind === "date" ? when.date : t("recent.yesterday")}
    </time>
  );
}
