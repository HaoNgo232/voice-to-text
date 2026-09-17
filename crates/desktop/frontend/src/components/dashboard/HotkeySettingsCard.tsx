import React, { useState } from 'react';
import { KeyboardIcon, CheckIcon, Pencil1Icon, Cross2Icon, UpdateIcon } from '../icons';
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
    <div className="settings-card">
      <div className="settings-card-header">
        <div className="card-title">
          <KeyboardIcon width={14} height={14} />
          <span>Phím tắt kích hoạt toàn cục</span>
        </div>

        {successMsg && (
          <span className="tag tag-green">
            <CheckIcon width={10} height={10} />
            <span>{successMsg}</span>
          </span>
        )}
      </div>

      <p className="card-desc">
        Bấm tổ hợp phím này ở bất kỳ ứng dụng nào trong hệ điều hành để bắt đầu nhập liệu bằng giọng nói.
      </p>

      {!isEditing ? (
        <div className="hotkey-display">
          <HotkeyBadges hotkey={currentHotkey} className="hotkey-badges" />

          <button
            type="button"
            className="btn-secondary"
            onClick={() => {
              setIsEditing(true);
              setCandidateHotkey(currentHotkey);
              setErrorMsg(null);
            }}
          >
            <Pencil1Icon width={12} height={12} />
            <span>Gán lại phím</span>
          </button>
        </div>
      ) : (
        <div className="hotkey-edit-box">
          <div className="hotkey-inline-inputs">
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

          <span style={{ fontSize: '11px', color: 'var(--text-secondary)' }}>
            Nhấn trực tiếp tổ hợp phím trên bàn phím của bạn.
          </span>

          {errorMsg && (
            <span style={{ fontSize: '11px', color: 'var(--pastel-red-text)' }}>
              {errorMsg}
            </span>
          )}
        </div>
      )}
    </div>
  );
};
