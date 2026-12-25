import { useId } from "react";

export interface RadioOption<T extends string> {
  value: T;
  label: string;
  hint?: string;
}

export interface RadioListProps<T extends string> {
  label: string;
  value: T;
  options: readonly RadioOption<T>[];
  onValueChange: (value: T) => void;
}

/** A vertical list of choices, each with room for an explanation. */
export function RadioList<T extends string>({
  label,
  value,
  options,
  onValueChange,
}: RadioListProps<T>) {
  const id = useId();
  return (
    <fieldset className="m-0 flex flex-col gap-1.5 border-0 p-0">
      <legend className="mb-1.5 p-0 text-label font-medium text-ink-muted">{label}</legend>
      {options.map((option) => (
        <label
          key={option.value}
          className="flex cursor-pointer items-start gap-2.5 rounded-md border border-line px-3 py-2 has-checked:border-brand has-checked:bg-brand-soft"
        >
          <input
            type="radio"
            name={id}
            value={option.value}
            checked={option.value === value}
            aria-describedby={option.hint ? `${id}-${option.value}` : undefined}
            aria-label={option.label}
            className="m-0 mt-0.5 size-4 accent-brand"
            onChange={() => {
              onValueChange(option.value);
            }}
          />
          <span className="flex flex-col gap-0.5">
            <span className="text-body font-medium">{option.label}</span>
            {option.hint ? (
              <span id={`${id}-${option.value}`} className="text-label text-ink-muted">
                {option.hint}
              </span>
            ) : null}
          </span>
        </label>
      ))}
    </fieldset>
  );
}
