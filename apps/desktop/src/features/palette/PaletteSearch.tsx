import { Search } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Kbd } from "@/components/ui/Kbd";
import { cn } from "@/lib/cn";
import { availableCommands, type PaletteCommand } from "./commands";
import { searchCommands } from "./search";

export interface PaletteSearchProps {
  onClose: () => void;
}

/** The search field and list of the command palette. The field keeps the focus; arrow keys move
 * through the list and Enter runs a command. */
export function PaletteSearch({ onClose }: PaletteSearchProps) {
  const { t } = useTranslation();
  const id = useId();
  const [query, setQuery] = useState("");
  const [picked, setPicked] = useState(0);
  const list = useRef<HTMLUListElement>(null);
  // What is possible doesn't change while the palette is open.
  const [commands] = useState(availableCommands);
  const found = useMemo(() => searchCommands(commands, query), [commands, query]);
  const active = Math.min(picked, Math.max(0, found.length - 1));

  useEffect(() => {
    list.current?.children[active]?.scrollIntoView({ block: "nearest" });
  }, [active, found]);

  const run = (command: PaletteCommand | undefined) => {
    if (!command) return;
    onClose();
    // After the dialog has given the focus back.
    setTimeout(command.run, 0);
  };
  const move = (by: number) => {
    if (found.length > 0) setPicked((active + by + found.length) % found.length);
  };

  return (
    <>
      <div className="flex items-center gap-2.5 border-b border-line px-4">
        <Search size={18} strokeWidth={1.75} aria-hidden className="flex-none text-ink-muted" />
        <input
          type="text"
          role="combobox"
          autoFocus
          aria-label={t("palette.placeholder")}
          aria-expanded
          aria-controls={id}
          aria-autocomplete="list"
          aria-activedescendant={found.length > 0 ? `${id}-${active}` : undefined}
          placeholder={t("palette.placeholder")}
          value={query}
          className="h-12 min-w-0 flex-1 border-0 bg-transparent text-title text-ink outline-none"
          onChange={(e) => {
            setQuery(e.target.value);
            setPicked(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") move(1);
            else if (e.key === "ArrowUp") move(-1);
            else if (e.key === "Enter") run(found[active]);
            else return;
            e.preventDefault();
          }}
        />
      </div>
      <ul
        ref={list}
        id={id}
        role="listbox"
        aria-label={t("palette.results")}
        className="m-0 min-h-0 list-none overflow-y-auto p-1.5"
      >
        {found.map((command, index) => (
          <li
            key={command.id}
            id={`${id}-${index}`}
            role="option"
            aria-selected={index === active}
            className={cn(
              "flex h-9 cursor-pointer items-center gap-3 rounded-md px-2.5 text-body",
              index === active && "bg-selected",
            )}
            onPointerMove={() => {
              setPicked(index);
            }}
            onClick={() => {
              run(command);
            }}
          >
            <span className="min-w-0 truncate">{command.label}</span>
            <span className="flex-1 text-caption text-ink-muted">{command.group}</span>
            {command.shortcut ? <Kbd>{command.shortcut}</Kbd> : null}
          </li>
        ))}
      </ul>
      {found.length === 0 ? (
        <p role="status" className="m-0 px-4 pb-4 text-body text-ink-muted">
          {t("palette.empty")}
        </p>
      ) : null}
    </>
  );
}
