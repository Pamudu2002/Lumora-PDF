import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { cn } from "@/lib/cn";

export interface ColorOption<T extends string> {
  value: T;
  /** The color's name. */
  label: string;
  /** Background class of the swatch, e.g. "bg-hl-yellow". */
  className: string;
}

export interface ColorPickerProps<T extends string> {
  label: string;
  /** The chosen color, or null when it isn't one of the options. */
  value: T | null;
  options: readonly ColorOption<T>[];
  onValueChange: (value: T) => void;
}

/** A row of color swatches; arrow keys move between them. */
export function ColorPicker<T extends string>({
  label,
  value,
  options,
  onValueChange,
}: ColorPickerProps<T>) {
  return (
    <ToggleGroup.Root
      type="single"
      value={value ?? ""}
      aria-label={label}
      className="flex items-center gap-2"
      onValueChange={(next) => {
        const option = options.find((o) => o.value === next);
        if (option) onValueChange(option.value);
      }}
    >
      {options.map((option) => (
        <ToggleGroup.Item
          key={option.value}
          value={option.value}
          aria-label={option.label}
          title={option.label}
          className={cn(
            "size-[22px] cursor-pointer rounded-pill border border-line-strong p-0",
            "data-[state=on]:outline-2 data-[state=on]:outline-offset-2 data-[state=on]:outline-focus",
            option.className,
          )}
        />
      ))}
    </ToggleGroup.Root>
  );
}
