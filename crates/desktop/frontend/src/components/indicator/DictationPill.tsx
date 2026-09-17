import React from 'react';
import { MicIcon, UpdateIcon, CheckIcon, ExclamationTriangleIcon } from '../icons';
import { HotkeyBadges } from '../common/HotkeyBadges';
import { Waveform } from './Waveform';
import type { DictationStateName } from '../../types';

interface DictationPillProps {
  state: DictationStateName;
  secondsElapsed: number;
  latencyMs?: number;
  hotkey?: string;
  onClick?: () => void;
}

export const DictationPill: React.FC<DictationPillProps> = ({
  state,
  secondsElapsed,
  latencyMs,
  hotkey = 'Ctrl+Space',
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
      subcontent = latencyMs ? `${latencyMs}ms latency` : 'sub-300ms latency';
      break;

    case 'Error':
      stateClass = 'state-error';
      title = 'Lỗi phiên âm';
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

  return (
    <div
      className={`dictation-pill ${stateClass}`}
      onClick={onClick}
      role="status"
      aria-live="polite"
    >
      <div className="pill-icon-box">{icon}</div>

      <div className="pill-content">
        <div className="pill-status-text">{title}</div>
        <div className="pill-subtext">{subcontent}</div>
      </div>

      {state === 'SessionActive' && <Waveform />}
    </div>
  );
};
