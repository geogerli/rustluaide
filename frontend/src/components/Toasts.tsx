import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { useAppStore } from "../store";

export default function Toasts() {
  const toasts = useAppStore((s) => s.toasts);
  const dismiss = useAppStore((s) => s.dismissToast);

  return (
    <div className="toast-stack">
      {toasts.map((toast) => {
        const Icon =
          toast.kind === "error" ? AlertCircle : toast.kind === "success" ? CheckCircle2 : Info;
        return (
          <div key={toast.id} className={`toast ${toast.kind}`}>
            <Icon size={15} />
            <span>{toast.text}</span>
            <button onClick={() => dismiss(toast.id)}>
              <X size={13} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
