import { cn } from "@/lib/cn";

export interface SelectOption<T extends string> {
  value: T;
  label: string;
}

export interface SelectProps<T extends string> {
  id?: string;
  /** Accessible name, when there is no `<label>` for `id`. */
  label?: string;
  value: T;
  options: readonly SelectOption<T>[];
  onValueChange: (value: T) => void;
  className?: string;
}

/** A native drop-down list in the app's style. */
export function Select<T extends string>({
  id,
  label,
  value,
  options,
  onValueChange,
  className,
}: SelectProps<T>) {
  return (
    <select
      id={id}
      aria-label={label}
      value={value}
      className={cn(
        "h-control-sm min-w-0 rounded-md border border-line-strong bg-surface px-2 text-body text-ink outline-none focus:border-focus",
        className,
      )}
      onChange={(e) => {
        const option = options.find((o) => o.value === e.target.value);
        if (option) onValueChange(option.value);
      }}
    >
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}
