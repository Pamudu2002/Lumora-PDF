export interface CheckboxProps {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onCheckedChange: (checked: boolean) => void;
}

/** A checkbox with its label. */
export function Checkbox({ label, checked, disabled = false, onCheckedChange }: CheckboxProps) {
  return (
    <label
      className={`flex items-center gap-2 text-body ${disabled ? "opacity-45" : "cursor-pointer"}`}
    >
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        className="m-0 size-4 flex-none accent-brand"
        onChange={(e) => {
          onCheckedChange(e.target.checked);
        }}
      />
      {label}
    </label>
  );
}
