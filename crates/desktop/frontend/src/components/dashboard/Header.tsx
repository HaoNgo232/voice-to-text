import React from 'react';
import { MicIcon } from '../icons';

interface HeaderProps {
  statusText?: string;
  isOnline?: boolean;
  onToggleMobileView?: () => void;
  isMobileViewActive?: boolean;
}

export const Header: React.FC<HeaderProps> = ({
  statusText = 'Clipboard Paste Injection',
  isOnline = true,
  onToggleMobileView,
  isMobileViewActive = false,
}) => {
  return (
    <header className="desktop-system-bar h-10 bg-[var(--bg-surface)] border-b border-[var(--border-subtle)] flex items-center justify-between px-5 text-xs text-[var(--text-secondary)] select-none">
      <div className="sys-brand flex items-center gap-2 font-semibold text-[var(--text-primary)] tracking-tight">
        <MicIcon width={16} height={16} className="text-[var(--text-primary)]" />
        <span>Voice-to-Text Desktop</span>
        <span className="text-[11px] text-[var(--text-secondary)] font-normal ml-1">Tauri v1.0</span>
      </div>

      <div className="sys-info flex items-center gap-3">
        {onToggleMobileView && (
          <button
            type="button"
            onClick={onToggleMobileView}
            className="text-[11px] px-2.5 py-1 rounded bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:border-[#D5D5D3] transition-colors cursor-pointer"
            data-testid="btn-toggle-mobile-view"
            title="Xem màn hình cài đặt Android"
          >
            {isMobileViewActive ? '← Quay lại Desktop' : 'Android Settings'}
          </button>
        )}
        <span className="font-mono text-[11px] text-[var(--text-secondary)] hidden sm:inline">
          whisper-large-v3-turbo (Groq Cloud)
        </span>
        <div className={`status-badge ${isOnline ? '' : 'warning'}`}>
          <span className="status-badge-dot" />
          <span>{statusText}</span>
        </div>
      </div>
    </header>
  );
};
