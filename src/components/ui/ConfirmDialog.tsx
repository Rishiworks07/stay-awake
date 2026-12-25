interface ConfirmDialogProps {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  cancelLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel,
  cancelLabel = "Cancel",
  danger = false,
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-[3px]"
      role="dialog"
      aria-modal="true"
    >
      <div className="w-full max-w-[340px] rounded-2xl border border-line-strong bg-surface p-5 shadow-2xl">
        <h3 className="text-[15px] font-semibold tracking-tight text-ink">{title}</h3>
        <p className="mt-2 text-[13px] leading-relaxed text-ink-secondary">{description}</p>
        <div className="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="cursor-pointer rounded-xl border border-line bg-surface-elevated px-3.5 py-2 text-[12.5px] font-medium text-ink-secondary transition hover:border-line-strong hover:text-ink"
          >
            {cancelLabel}
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className={`cursor-pointer rounded-xl px-3.5 py-2 text-[12.5px] font-semibold transition ${
              danger
                ? "bg-danger text-white hover:opacity-90"
                : "bg-accent text-accent-ink hover:opacity-90"
            }`}
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
