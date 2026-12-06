import { useLocale } from "../contexts/LocaleContext";

interface ToastProps {
  message: string | null;
  canUndo: boolean;
  onUndo: () => void;
  onPause?: () => void;
  onResume?: () => void;
}

export function Toast({ message, canUndo, onUndo, onPause, onResume }: ToastProps) {
  const { isZh } = useLocale();
  return (
    <div
      className={`toast${message ? " show" : ""}`}
      role="status"
      aria-live="polite"
      onMouseEnter={onPause}
      onMouseLeave={onResume}
      onFocus={onPause}
      onBlur={onResume}
    >
      <span>{message ?? ""}</span>
      {canUndo && (
        <button type="button" className="toast-undo" onClick={onUndo}>
          {isZh ? "撤回" : "Undo"}
        </button>
      )}
    </div>
  );
}
