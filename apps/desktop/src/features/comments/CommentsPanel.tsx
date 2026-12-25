import { Ellipsis, ListFilter } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/Menu";
import type { CommentFormat, OpenDocument } from "@/lib/ipc";
import { CommentCard } from "./CommentCard";
import { CommentFilters } from "./CommentFilters";
import {
  NO_FILTER,
  filterComments,
  groupComments,
  typeOf,
  type CommentFilter,
  type CommentGroup,
  type CommentGrouping,
} from "./commentList";
import { loadComments, saveComments } from "./exchangeComments";
import { useComments } from "./useComments";

const ICON = { size: 16, strokeWidth: 1.75 } as const;
const FORMATS: readonly CommentFormat[] = ["markdown", "csv", "xfdf"];
/** Comments shown at first, and added by "Show more". */
const PAGE = 200;

/** The Comments tab of the sidebar: every annotation with its replies, to read, answer and sort. */
export function CommentsPanel({ doc }: { doc: OpenDocument }) {
  const { t } = useTranslation();
  const { comments, failed } = useComments(doc);
  const [grouping, setGrouping] = useState<CommentGrouping>("page");
  const [filter, setFilter] = useState<CommentFilter>(NO_FILTER);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const [message, setMessage] = useState<string | null>(null);

  const all = comments ?? [];
  const found = filterComments(all, filter);
  // Grouped before the cut, so "Show more" only adds at the end.
  const ordered = groupComments(found, grouping).flatMap((g) => g.comments);
  const groups = groupComments(ordered.slice(0, limit), grouping);
  const heading = ({ key }: CommentGroup) => {
    if (grouping === "page") return t("viewer.pageLabel", { page: Number(key) + 1 });
    if (grouping === "author") return key === "" ? t("comments.noAuthor") : key;
    const first = all.find((c) => typeOf(c) === key);
    return first ? t(`annotate.${typeOf(first)}`) : key;
  };

  const exportAs = async (format: CommentFormat) => {
    if (await saveComments(doc, format)) setMessage(t("comments.exported"));
  };
  const importFile = async () => {
    const count = await loadComments(doc);
    if (count !== null) {
      setMessage(count === 0 ? t("comments.nothingNew") : t("comments.imported", { count }));
    }
  };

  return (
    <>
      <div className="flex items-center gap-0.5 pt-3 pr-2 pb-2 pl-4">
        <h2 className="m-0 flex-1 text-title font-semibold">{t("comments.title")}</h2>
        <IconButton
          size="sm"
          label={t("comments.filter")}
          icon={<ListFilter {...ICON} />}
          active={filtersOpen || filter.type !== "all" || filter.status !== "all"}
          aria-expanded={filtersOpen}
          onClick={() => {
            setFiltersOpen(!filtersOpen);
          }}
        />
        <Menu
          align="end"
          trigger={
            <IconButton size="sm" label={t("comments.exchange")} icon={<Ellipsis {...ICON} />} />
          }
        >
          {FORMATS.map((format) => (
            <MenuItem
              key={format}
              disabled={all.length === 0}
              onSelect={() => void exportAs(format)}
            >
              {t("comments.exportAs", { format: t(`comments.formats.${format}`) })}
            </MenuItem>
          ))}
          <MenuSeparator />
          <MenuItem onSelect={() => void importFile()}>{t("comments.import")}</MenuItem>
        </Menu>
      </div>
      <div className="flex flex-col gap-2 px-3 pb-2">
        <input
          type="search"
          aria-label={t("comments.search")}
          placeholder={t("comments.search")}
          value={filter.query}
          className="h-control-sm w-full rounded-md border border-line-strong bg-surface px-2 text-body text-ink outline-none focus:border-focus"
          onChange={(e) => {
            setFilter({ ...filter, query: e.target.value });
          }}
        />
        {filtersOpen ? (
          <CommentFilters
            grouping={grouping}
            filter={filter}
            types={[...new Set(all.map(typeOf))]}
            onGroupingChange={setGrouping}
            onFilterChange={(patch) => {
              setFilter({ ...filter, ...patch });
            }}
          />
        ) : null}
        {message ? (
          <p role="status" className="m-0 text-label text-ink-muted">
            {message}
          </p>
        ) : null}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-3 pb-3">
        {failed ? (
          <p className="m-0 p-1 text-body text-ink-muted">{t("comments.error")}</p>
        ) : comments === null ? null : found.length === 0 ? (
          <p className="m-0 p-1 text-body text-ink-muted">
            {t(all.length === 0 ? "comments.empty" : "comments.noMatch")}
          </p>
        ) : (
          groups.map((group) => (
            <section key={group.key} aria-label={heading(group)}>
              <h3 className="m-0 truncate px-1 pt-2 pb-1.5 text-label font-medium text-ink-muted">
                {heading(group)}
              </h3>
              <ul className="m-0 flex list-none flex-col gap-2 p-0">
                {group.comments.map((comment) => (
                  <CommentCard key={comment.annotation.id} docId={doc.id} comment={comment} />
                ))}
              </ul>
            </section>
          ))
        )}
        {found.length > limit ? (
          <Button
            size="sm"
            className="mt-3 w-full"
            onClick={() => {
              setLimit(limit + PAGE);
            }}
          >
            {t("comments.showMore", { count: found.length - limit })}
          </Button>
        ) : null}
      </div>
    </>
  );
}
