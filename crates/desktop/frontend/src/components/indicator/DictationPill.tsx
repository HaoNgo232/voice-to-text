import React from 'react';
import {
  MicIcon,
  UpdateIcon,
  CheckIcon,
  ExclamationTriangleIcon,
  Cross2Icon,
  StopIcon,
} from '../icons';
import { HotkeyBadges } from '../common/HotkeyBadges';
import { Waveform } from './Waveform';
import type { DictationStateName } from '../../types';

export interface DictationPillProps {
  state: DictationStateName;
  secondsElapsed: number;
  latencyMs?: number;
  transcriptSnippet?: string;
  hotkey?: string;
  errorMessage?: string;
  onStop?: () => void;
  onCancel?: () => void;
  onDragStart?: () => void;
  onClick?: () => void;
}

export const DictationPill: React.FC<DictationPillProps> = ({
  state,
  secondsElapsed,
  latencyMs,
  transcriptSnippet,
  hotkey = 'Ctrl+Space',
  errorMessage,
  onStop,
  onCancel,
  onDragStart,
  onClick,
}) => {
  const formatTimer = (totalSeconds: number): string => {
    const mins = Math.floor(totalSeconds / 60);
    const secs = totalSeconds % 60;
    return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  };

  let stateClass = 'state-idle';
  let title = 'Sẵn sàng';
  let icon: React.ReactNode = <MicIcon width={14} height={14} />;
  let subcontent: React.ReactNode = <HotkeyBadges hotkey={hotkey} />;

  switch (state) {
    case 'SessionActive':
      stateClass = 'state-sessionactive';
      title = 'Đang nghe...';
      icon = <MicIcon width={14} height={14} />;
      subcontent = formatTimer(secondsElapsed);
      break;

    case 'Transcribing':
      stateClass = 'state-transcribing';
      title = 'Groq Whisper...';
      icon = <UpdateIcon width={14} height={14} className="spinner-icon" />;
      subcontent = 'Đang giải mã âm thanh';
      break;

    case 'Success':
      stateClass = 'state-success';
      title = 'Đã chèn văn bản!';
      icon = <CheckIcon width={14} height={14} />;
      subcontent = transcriptSnippet
        ? `${transcriptSnippet} • ${latencyMs ? `${latencyMs}ms` : 'sub-300ms'}`
        : latencyMs
        ? `độ trễ ${latencyMs}ms`
        : 'độ trễ dưới 300ms';
      break;

    case 'Error':
      stateClass = 'state-error';
      title = (errorMessage?.includes('Audio encoding error') || errorMessage?.includes('Opus'))
        ? 'Lỗi nén âm thanh'
        : 'Lỗi phiên âm';
      icon = <ExclamationTriangleIcon width={14} height={14} />;
      subcontent = <HotkeyBadges hotkey={hotkey} />;
      break;

    case 'Idle':
    default:
      stateClass = 'state-idle';
      title = 'Sẵn sàng';
      icon = <MicIcon width={14} height={14} />;
      subcontent = <HotkeyBadges hotkey={hotkey} />;
      break;
  }

  // Dragging the pill moves the whole overlay window, except when the user is
  // interacting with one of the pill action buttons. Only primary (left) clicks start drag.
  const handleMouseDown = (event: React.MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    if (!onDragStart) return;
    if ((event.target as HTMLElement).closest('button')) return;
    onDragStart();
  };

  return (
    <div
      className={`dictation-pill ${stateClass}${onDragStart ? ' pill-draggable' : ''}`}
      onMouseDown={handleMouseDown}
      onClick={onClick}
      role="status"
      aria-live="polite"
    >
      <div className="pill-icon-box">{icon}</div>

      <div className="pill-content" title={transcriptSnippet}>
        <div className="pill-status-text">{title}</div>
        <div className="pill-subtext">{subcontent}</div>
      </div>

      {state === 'SessionActive' && <Waveform />}

      {state === 'Transcribing' && (
        <div className="pill-progress" role="progressbar" aria-label="Đang xử lý phiên âm">
          <div className="pill-progress-bar" />
        </div>
      )}

      <div className="pill-actions">
        {state === 'SessionActive' && onStop && (
          <button
            type="button"
            className="pill-btn-action pill-btn-stop"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation();
              onStop();
            }}
            title="Dừng và chèn văn bản"
            aria-label="Dừng và chèn văn bản"
          >
            <StopIcon width={11} height={11} />
          </button>
        )}

        {onCancel && (
          <button
            type="button"
            className="pill-btn-action pill-btn-cancel"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation();
              onCancel();
            }}
            title="Tắt / Hủy phiên âm (Esc)"
            aria-label="Tắt / Hủy phiên âm"
          >
            <Cross2Icon width={12} height={12} />
          </button>
        )}
      </div>
    </div>
  );
};
