import { useTranslation } from "react-i18next";
import { cn } from "@/lib/cn";

const TONES: Record<string, string> = {
  Accepted: "bg-success-soft text-success",
  Rejected: "bg-danger-soft text-danger",
};

const KNOWN = ["Accepted", "Rejected", "Completed", "Cancelled"] as const;

/** The review status of a comment as a small label. */
export function CommentStatus({ status }: { status: string }) {
  const { t } = useTranslation();
  const known = KNOWN.find((s) => s === status);
  return (
    <span
      className={cn(
        "self-start rounded-sm px-1.5 py-0.5 text-caption font-medium",
        TONES[status] ?? "bg-brand-soft text-brand",
      )}
    >
      {known ? t(`comments.statuses.${known}`) : status}
    </span>
  );
}
