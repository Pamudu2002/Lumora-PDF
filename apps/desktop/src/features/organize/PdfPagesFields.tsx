import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Select } from "@/components/ui/Select";
import { TextField } from "@/components/ui/TextField";
import { openErrorMessage } from "@/lib/errors";
import { IpcError, inspectFile } from "@/lib/ipc";
import { parsePageRange } from "@/lib/pageRange";
import { fileNameOf } from "@/lib/paths";

/** Pages of another PDF. */
export interface PdfPages {
  pageCount: number;
  password: string | null;
  /** Which pages as typed, or null for all. */
  range: string | null;
}

export interface PdfPagesFieldsProps {
  path: string;
  /** Null until the file has been read. */
  value: PdfPages | null;
  onValueChange: (value: PdfPages) => void;
}

/** Which pages of a PDF to insert, after asking for its password if it has one. */
export function PdfPagesFields({ path, value, onValueChange }: PdfPagesFieldsProps) {
  const { t } = useTranslation();
  const [password, setPassword] = useState("");
  const [problem, setProblem] = useState<{ locked: boolean; message: string } | null>(null);

  const read = (secret?: string) =>
    inspectFile(path, secret)
      .then(({ pageCount }) => {
        setProblem(null);
        onValueChange({ pageCount, password: secret ?? null, range: null });
      })
      .catch((error: unknown) => {
        const kind = error instanceof IpcError ? error.kind : null;
        if (kind === "passwordRequired")
          setProblem({ locked: true, message: t("insertPages.password") });
        else if (kind === "wrongPassword")
          setProblem({ locked: true, message: t("insertPages.wrongPassword") });
        else setProblem({ locked: false, message: openErrorMessage(error) });
      });
  useEffect(() => {
    void read();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once for each file
  }, [path]);

  const file = (
    <p className="m-0 truncate text-body" title={path}>
      <span className="text-ink-muted">{t("insertPages.from")}</span>{" "}
      <span className="font-semibold">{fileNameOf(path)}</span>
    </p>
  );
  if (problem) {
    return (
      <>
        {file}
        {problem.locked ? (
          <div className="flex items-end gap-2">
            <div className="flex-1">
              <TextField
                label={problem.message}
                type="password"
                autoFocus
                value={password}
                onValueChange={setPassword}
                onKeyDown={(e) => {
                  if (e.key !== "Enter") return;
                  e.preventDefault();
                  void read(password);
                }}
              />
            </div>
            <Button onClick={() => void read(password)}>{t("insertPages.unlock")}</Button>
          </div>
        ) : (
          <p role="alert" className="m-0 text-body text-danger">
            {problem.message}
          </p>
        )}
      </>
    );
  }
  if (!value) {
    return (
      <>
        {file}
        <p className="m-0 text-body text-ink-muted">{t("insertPages.reading")}</p>
      </>
    );
  }
  const { pageCount, range } = value;
  const invalid = range !== null && range !== "" && parsePageRange(range, pageCount) === null;
  return (
    <>
      {file}
      <div className="flex flex-col gap-1.5">
        <span className="text-label font-medium text-ink-muted">{t("insertPages.which")}</span>
        <Select
          label={t("insertPages.which")}
          value={range === null ? "all" : "some"}
          className="h-control"
          options={[
            { value: "all", label: t("insertPages.all", { count: pageCount }) },
            { value: "some", label: t("insertPages.some") },
          ]}
          onValueChange={(next) => {
            onValueChange({ ...value, range: next === "all" ? null : "" });
          }}
        />
        {range === null ? null : (
          <TextField
            label={t("insertPages.which")}
            hideLabel
            autoFocus
            placeholder={t("print.rangePlaceholder")}
            value={range}
            error={invalid ? t("insertPages.rangeInvalid", { count: pageCount }) : null}
            onValueChange={(text) => {
              onValueChange({ ...value, range: text });
            }}
          />
        )}
      </div>
    </>
  );
}
