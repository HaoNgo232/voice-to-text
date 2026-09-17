import React, { useState } from 'react';
import { CheckIcon, Cross2Icon, UpdateIcon } from '../icons';
import { HotkeyBadges } from '../common/HotkeyBadges';
import { safeInvoke } from '../../utils/ipc';

interface HotkeySettingsCardProps {
  initialHotkey: string;
  onHotkeyUpdated?: (hotkey: string) => void;
}

export const HotkeySettingsCard: React.FC<HotkeySettingsCardProps> = ({
  initialHotkey,
  onHotkeyUpdated,
}) => {
  const [currentHotkey, setCurrentHotkey] = useState(initialHotkey);
  const [isEditing, setIsEditing] = useState(false);
  const [candidateHotkey, setCandidateHotkey] = useState(initialHotkey);
  const [isSaving, setIsSaving] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);

  React.useEffect(() => {
    setCurrentHotkey(initialHotkey);
    setCandidateHotkey(initialHotkey);
  }, [initialHotkey]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    e.preventDefault();
    const keys: string[] = [];

    if (e.ctrlKey) keys.push('ctrl');
    if (e.altKey) keys.push('alt');
    if (e.shiftKey) keys.push('shift');
    if (e.metaKey) keys.push('super');

    const key = e.key.toLowerCase();
    if (!['control', 'alt', 'shift', 'meta'].includes(key)) {
      if (key === ' ') {
        keys.push('space');
      } else {
        keys.push(key);
      }
    }

    if (keys.length > 0) {
      setCandidateHotkey(keys.join('+'));
    }
  };

  const handleApply = async () => {
    const trimmed = candidateHotkey.trim();
    if (!trimmed) return;
    setIsSaving(true);
    setErrorMsg(null);
    try {
      await safeInvoke('set_hotkey', { hotkey: trimmed });
      setCurrentHotkey(trimmed);
      setIsEditing(false);
      setSuccessMsg('Đã cập nhật phím tắt');
      onHotkeyUpdated?.(trimmed);
      setTimeout(() => setSuccessMsg(null), 2500);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <div className="form-group flex flex-col gap-1.5">
      <div className="form-label text-xs uppercase font-medium text-[var(--text-secondary)] flex justify-between items-center">
        <span>PHÍM TẮT KÍCH HOẠT TOÀN CỤC</span>
        {successMsg ? (
          <span className="tag tag-green">
            <CheckIcon width={10} height={10} />
            <span>{successMsg}</span>
          </span>
        ) : (
          <span className="form-hint text-[11px] text-[var(--text-secondary)]">Nhấp để gán lại</span>
        )}
      </div>

      {!isEditing ? (
        <div className="hotkey-box bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-lg px-3.5 py-2.5 flex items-center justify-between">
          <HotkeyBadges hotkey={currentHotkey} className="hotkey-badges flex items-center gap-1.5" />

          <button
            type="button"
            className="btn-tool border-none bg-transparent hover:bg-[var(--bg-surface-hover)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer rounded transition-colors"
            onClick={() => {
              setIsEditing(true);
              setCandidateHotkey(currentHotkey);
              setErrorMsg(null);
            }}
          >
            <span>Đổi phím</span>
          </button>
        </div>
      ) : (
        <div className="hotkey-edit-box flex flex-col gap-2 p-3 bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-lg">
          <div className="hotkey-inline-inputs flex gap-2">
            <input
              type="text"
              className="text-input"
              value={candidateHotkey}
              onKeyDown={handleKeyDown}
              onChange={(e) => setCandidateHotkey(e.target.value)}
              placeholder="Bấm tổ hợp phím (vd: ctrl+space)"
              autoFocus
            />
            <button
              type="button"
              className="btn-primary"
              onClick={handleApply}
              disabled={isSaving}
            >
              {isSaving ? (
                <UpdateIcon width={12} height={12} className="spinner-icon" />
              ) : (
                <CheckIcon width={12} height={12} />
              )}
              <span>Áp dụng</span>
            </button>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => {
                setIsEditing(false);
                setErrorMsg(null);
              }}
            >
              <Cross2Icon width={12} height={12} />
              <span>Hủy</span>
            </button>
          </div>

          <span className="text-[11px] text-[var(--text-secondary)]">
            Nhấn trực tiếp tổ hợp phím trên bàn phím của bạn.
          </span>

          {errorMsg && (
            <span className="text-[11px] text-[var(--pastel-red-text)]">
              {errorMsg}
            </span>
          )}
        </div>
      )}
    </div>
  );
};
