import React from 'react';
import { safeInvoke } from '../../utils/ipc';
import type { ActivationMode } from '../../types';

interface ActivationModeCardProps {
  currentMode: ActivationMode;
  onModeChanged?: (mode: ActivationMode) => void;
}

export const ActivationModeCard: React.FC<ActivationModeCardProps> = ({
  currentMode,
  onModeChanged,
}) => {
  const handleSelectMode = async (mode: ActivationMode) => {
    try {
      await safeInvoke('set_activation_mode', { mode });
      onModeChanged?.(mode);
    } catch (err) {
      console.error('Không thể cập nhật chế độ kích hoạt:', err);
    }
  };

  return (
    <div className="form-group flex flex-col gap-1.5">
      <div className="form-label text-xs uppercase font-medium text-[var(--text-secondary)]">
        CHẾ ĐỘ KÍCH HOẠT (ACTIVATION MODE)
      </div>

      <div className="segmented-control grid grid-cols-2 bg-[var(--bg-surface-elevated)] p-1 rounded-md border border-[var(--border-subtle)] gap-1" role="radiogroup" aria-label="Chế độ kích hoạt">
        <button
          type="button"
          role="radio"
          aria-checked={currentMode !== 'push_to_talk'}
          className={`segment-btn text-xs py-1.5 px-2 rounded cursor-pointer transition-all ${currentMode !== 'push_to_talk' ? 'active' : ''}`}
          onClick={() => handleSelectMode('toggle')}
        >
          Chạm bật/tắt
        </button>

        <button
          type="button"
          role="radio"
          aria-checked={currentMode === 'push_to_talk'}
          className={`segment-btn text-xs py-1.5 px-2 rounded cursor-pointer transition-all ${currentMode === 'push_to_talk' ? 'active' : ''}`}
          onClick={() => handleSelectMode('push_to_talk')}
        >
          Giữ để nói (PTT)
        </button>
      </div>
    </div>
  );
};
