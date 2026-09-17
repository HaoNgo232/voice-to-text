import React from 'react';
import { Mic, Loader2, Check, AlertTriangle } from 'lucide-react';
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

  const formatHotkey = (shortcut: string) => {
    const parts = shortcut.split('+').map((p) => p.trim()).filter(Boolean);
    return parts.map((part, index) => (
      <React.Fragment key={part}>
        {index > 0 && <span>+</span>}
        <kbd>{part.length <= 4 ? part.toUpperCase() : part.charAt(0).toUpperCase() + part.slice(1)}</kbd>
      </React.Fragment>
    ));
  };

  let stateClass = 'state-idle';
  let title = 'Sẵn sàng';
  let icon = <Mic size={14} />;
  let subcontent: React.ReactNode = formatHotkey(hotkey);

  switch (state) {
    case 'SessionActive':
      stateClass = 'state-sessionactive';
      title = 'Đang nghe...';
      icon = <Mic size={14} />;
      subcontent = formatTimer(secondsElapsed);
      break;

    case 'Transcribing':
      stateClass = 'state-transcribing';
      title = 'Groq Whisper...';
      icon = <Loader2 size={14} className="spinner-icon" />;
      subcontent = 'Đang giải mã âm thanh';
      break;

    case 'Success':
      stateClass = 'state-success';
      title = 'Đã chèn văn bản!';
      icon = <Check size={14} strokeWidth={2.5} />;
      subcontent = latencyMs ? `${latencyMs}ms latency` : 'sub-300ms latency';
      break;

    case 'Error':
      stateClass = 'state-idle';
      title = 'Lỗi phiên âm';
      icon = <AlertTriangle size={14} />;
      subcontent = formatHotkey(hotkey);
      break;

    case 'Idle':
    default:
      stateClass = 'state-idle';
      title = 'Sẵn sàng';
      icon = <Mic size={14} />;
      subcontent = formatHotkey(hotkey);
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
