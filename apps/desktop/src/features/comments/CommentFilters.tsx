import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Select } from "@/components/ui/Select";
import type { CommentFilter, CommentGrouping, CommentType, StatusFilter } from "./commentList";

const GROUPINGS: readonly CommentGrouping[] = ["page", "author", "type"];
const STATUSES: readonly StatusFilter[] = ["all", "open", "Accepted", "Rejected", "Completed"];

export interface CommentFiltersProps {
  grouping: CommentGrouping;
  filter: CommentFilter;
  /** The types that occur in the document. */
  types: readonly CommentType[];
  onGroupingChange: (grouping: CommentGrouping) => void;
  onFilterChange: (patch: Partial<CommentFilter>) => void;
}

/** How the comments are grouped, and which are shown. */
export function CommentFilters({
  grouping,
  filter,
  types,
  onGroupingChange,
  onFilterChange,
}: CommentFiltersProps) {
  const { t } = useTranslation();
  const id = useId();
  const label = "text-label text-ink-muted";
  return (
    <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1.5">
      <label htmlFor={`${id}-group`} className={label}>
        {t("comments.groupBy")}
      </label>
      <Select
        id={`${id}-group`}
        value={grouping}
        options={GROUPINGS.map((value) => ({ value, label: t(`comments.groupings.${value}`) }))}
        onValueChange={onGroupingChange}
      />
      <label htmlFor={`${id}-type`} className={label}>
        {t("comments.type")}
      </label>
      <Select<CommentType | "all">
        id={`${id}-type`}
        value={filter.type}
        options={[
          { value: "all", label: t("comments.allTypes") },
          ...types.map((value) => ({ value, label: t(`annotate.${value}`) })),
        ]}
        onValueChange={(type) => {
          onFilterChange({ type });
        }}
      />
      <label htmlFor={`${id}-status`} className={label}>
        {t("comments.status")}
      </label>
      <Select
        id={`${id}-status`}
        value={filter.status}
        options={STATUSES.map((value) => ({ value, label: t(`comments.statuses.${value}`) }))}
        onValueChange={(status) => {
          onFilterChange({ status });
        }}
      />
    </div>
  );
}
