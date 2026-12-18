import { Minimize, X } from "lucide-react";
import { Button } from "./ui";
import { api } from "../lib/api";

export interface TitleBarProps {
  onOpenSettings?: () => void;
  minimizeToTray?: boolean;
  closeToTray?: boolean;
}

export function TitleBar({
  minimizeToTray = false,
  closeToTray = false,
}: TitleBarProps = {}) {
  return (
    <header
      className="drag-region flex h-10 items-center justify-between px-4 bg-[var(--border)]/50 border-b border-[var(--border)]"
      data-tauri-drag-region
    >
      <div className="drag-region flex flex-row items-center gap-2" data-tauri-drag-region>
        <div className="grid h-5 w-5 place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel)]">
          <svg
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
          >
            <rect width="18" height="18" x="3" y="3" rx="2" ry="2" />
            <line x1="3" y1="9" x2="21" y2="9" />
            <line x1="9" y1="21" x2="9" y2="21" />
          </svg>
        </div>
        <span className="min-w-0 truncate text-[12px] font-semibold text-[var(--text)]">
          WinCore X Lite
        </span>
      </div>
      <div className="flex flex-row items-center gap-1">
        <Button
          size="sm"
          variant="ghost"
          className="no-drag active:scale-95"
          icon={<Minimize size={12} />}
          data-tauri-drag-region="false"
          type="button"
          onClick={async () => {
            try {
              // When minimize-to-tray is enabled, hide the window to the tray
              // instead of minimizing to the taskbar. lib.rs CloseRequested
              // intercept also hides to tray on X when closeToTray is enabled.
              if (minimizeToTray) {
                await api.windowHide();
              } else {
                await api.windowMinimize();
              }
            } catch (err) {
              console.error("Pencere küçültülemedi:", err);
            }
          }}
        />
        <Button
          size="sm"
          variant="ghost"
          className="no-drag active:scale-95"
          icon={<X size={12} />}
          data-tauri-drag-region="false"
          type="button"
          onClick={async () => {
            try {
              // Always ask the backend to close; lib.rs prevents close and
              // hides to the tray when `close_to_tray` is enabled.
              await api.windowClose();
            } catch (err) {
              console.error("Pencere kapatılamadı:", err);
            }
          }}
        />
      </div>
    </header>
  );
}
