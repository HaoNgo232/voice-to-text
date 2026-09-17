import React from 'react';
import { MixerHorizontalIcon } from '../icons';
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

  const getModeDescription = (mode: ActivationMode) => {
    switch (mode) {
      case 'auto_hybrid':
        return 'Tự động phân biệt: Nhấn phím nhanh (<350ms) để bật/tắt (Toggle), hoặc giữ phím liên tục khi nói rồi nhả (Push-to-Talk).';
      case 'push_to_talk':
        return 'Dictation Session chỉ kích hoạt khi bạn đang giữ phím tắt. Nhả phím để ngay lập tức kết thúc và chèn văn bản.';
      case 'toggle':
        return 'Bấm phím tắt một lần để bắt đầu lắng nghe, bấm lại lần nữa để kết thúc và gửi phiên âm.';
    }
  };

  return (
    <div className="settings-card">
      <div className="settings-card-header">
        <div className="card-title">
          <MixerHorizontalIcon width={14} height={14} />
          <span>Chế độ kích hoạt (Activation Mode)</span>
        </div>
      </div>

      <p className="card-desc">{getModeDescription(currentMode)}</p>

      <div className="segmented-control" role="radiogroup" aria-label="Chế độ kích hoạt">
        <button
          type="button"
          role="radio"
          aria-checked={currentMode === 'auto_hybrid'}
          className={`segment-btn ${currentMode === 'auto_hybrid' ? 'active' : ''}`}
          onClick={() => handleSelectMode('auto_hybrid')}
        >
          Auto-Hybrid
        </button>

        <button
          type="button"
          role="radio"
          aria-checked={currentMode === 'toggle'}
          className={`segment-btn ${currentMode === 'toggle' ? 'active' : ''}`}
          onClick={() => handleSelectMode('toggle')}
        >
          Toggle (Nhấn-thả)
        </button>

        <button
          type="button"
          role="radio"
          aria-checked={currentMode === 'push_to_talk'}
          className={`segment-btn ${currentMode === 'push_to_talk' ? 'active' : ''}`}
          onClick={() => handleSelectMode('push_to_talk')}
        >
          Push-to-Talk
        </button>
      </div>
    </div>
  );
};
