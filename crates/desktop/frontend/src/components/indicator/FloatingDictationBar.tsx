import React, { useRef } from 'react';
import { MicIcon, UpdateIcon, CheckIcon, ExclamationTriangleIcon } from '../icons';
import type { AndroidFloatingBarState } from '../../types';

export interface FloatingDictationBarProps {
  state: AndroidFloatingBarState;
  secondsElapsed?: number;
  latencyMs?: number;
  errorMessage?: string;
  onMicTap?: () => void;
  onStop?: () => void;
  onCancel?: () => void;
  onRetry?: () => void;
}

const HOLD_THRESHOLD_MS = 350;

export function getFriendlyErrorMessage(rawMessage?: string): string {
  if (!rawMessage || !rawMessage.trim()) {
    return 'Lỗi phiên âm: Không thể xử lý âm thanh';
  }
  const msg = rawMessage.trim();
  if (msg.includes('Audio encoding error') || msg.includes('Opus')) {
    const match = msg.match(/(?:Opus encoding failed|Audio encoding error):\s*([^:]+)$/i);
    const reason = match ? match[1].trim() : '';
    return reason
      ? `Lỗi nén âm thanh: Không thể nén Opus (${reason})`
      : 'Lỗi nén âm thanh: Không thể nén Opus';
  }
  if (msg.includes('API key is missing') || msg.includes('API key')) {
    return 'Chưa cấu hình API Key. Vui lòng mở Cài đặt.';
  }
  if (/HTTP client error|timeout|connect error/i.test(msg)) {
    return 'Lỗi mạng: Không thể kết nối tới máy chủ Groq. Vui lòng thử lại.';
  }
  let cleanMsg = msg;
  while (
    cleanMsg.startsWith('Transcription failed:') ||
    cleanMsg.startsWith('Speech recognition error:')
  ) {
    cleanMsg = cleanMsg.substring(cleanMsg.indexOf(':') + 1).trim();
  }
  if (cleanMsg.startsWith('Lỗi:') || cleanMsg.startsWith('Lỗi phiên âm:')) {
    return cleanMsg;
  }
  return `Lỗi phiên âm: ${cleanMsg}`;
}

export const FloatingDictationBar: React.FC<FloatingDictationBarProps> = ({
  state,
  secondsElapsed = 0,
  latencyMs = 240,
  errorMessage = 'Lỗi kết nối Groq API (Audio đã lưu)',
  onMicTap,
  onStop,
  onCancel,
  onRetry,
}) => {
  const pointerDownTimeRef = useRef<number | null>(null);
  const isHoldingRef = useRef<boolean>(false);
  const ignoreNextClickRef = useRef<boolean>(false);

  const formatTimer = (totalSeconds: number): string => {
    const mins = Math.floor(totalSeconds / 60);
    const secs = totalSeconds % 60;
    return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    pointerDownTimeRef.current = Date.now();
    ignoreNextClickRef.current = false;

    if (state === 'idle' || state === 'retry') {
      isHoldingRef.current = true;
      onMicTap?.();
    }
  };

  const handlePointerUp = (_e: React.PointerEvent<HTMLDivElement>) => {
    if (pointerDownTimeRef.current === null) return;
    const elapsed = Date.now() - pointerDownTimeRef.current;
    pointerDownTimeRef.current = null;
    ignoreNextClickRef.current = true;

    if (isHoldingRef.current) {
      isHoldingRef.current = false;
      if (elapsed >= HOLD_THRESHOLD_MS) {
        // Sustained hold (Push-to-Talk) -> release stops recording and transcribes
        onStop?.();
      }
      // If elapsed < HOLD_THRESHOLD_MS, it's a tap-to-toggle start -> keep recording
    } else if (state === 'recording') {
      // Tapping/releasing while recording stops recording
      onStop?.();
    }
  };

  const handlePointerCancel = () => {
    pointerDownTimeRef.current = null;
    isHoldingRef.current = false;
  };

  const handleClick = (e: React.MouseEvent<HTMLDivElement>) => {
    e.stopPropagation();
    if (ignoreNextClickRef.current) {
      ignoreNextClickRef.current = false;
      return;
    }
    // Handle keyboard or synthetic clicks (e.g. testing or accessibility tools)
    if (state === 'idle' || state === 'retry') {
      onMicTap?.();
    } else if (state === 'recording') {
      onStop?.();
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      e.stopPropagation();
      if (state === 'idle' || state === 'retry') {
        onMicTap?.();
      } else if (state === 'recording') {
        onStop?.();
      }
    }
  };

  return (
    <div
      className={`floating-dictation-bar state-${state}`}
      data-testid="floating-dictation-bar"
      data-state={state}
      role="toolbar"
      aria-label="Floating Dictation Bar"
    >
      {/* Microphone Icon Button */}
      <div
        className="f-bar-mic"
        data-testid="f-bar-mic"
        onPointerDown={handlePointerDown}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        onClick={handleClick}
        onKeyDown={handleKeyDown}
        role="button"
        tabIndex={0}
        aria-label={
          state === 'recording'
            ? 'Dừng ghi âm'
            : 'Kích hoạt microphone (Chạm hoặc nhấn giữ)'
        }
      >
        {state === 'injected' ? (
          <CheckIcon width={15} height={15} />
        ) : state === 'retry' ? (
          <ExclamationTriangleIcon width={15} height={15} />
        ) : (
          <MicIcon width={15} height={15} />
        )}
      </div>

      {/* Center Status / Waveform / Timer */}
      <div className="f-bar-content">
        {state === 'idle' && (
          <div className="f-bar-text" data-testid="f-bar-status">
            Chạm để nói
          </div>
        )}

        {state === 'recording' && (
          <>
            <div className="f-bar-waves" data-testid="f-bar-waves">
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
              <div className="f-wave-bar" />
            </div>
            <div className="f-bar-sub" data-testid="f-bar-timer">
              {formatTimer(secondsElapsed)}
            </div>
          </>
        )}

        {state === 'transcribing' && (
          <>
            <div className="f-bar-text" data-testid="f-bar-status">
              Đang xử lý Groq...
            </div>
            <span
              data-testid="f-bar-spinner"
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                color: 'var(--text-primary)',
              }}
            >
              <UpdateIcon width={13} height={13} className="spinner-icon" />
            </span>
          </>
        )}

        {state === 'injected' && (
          <>
            <div className="f-bar-text" data-testid="f-bar-status">
              ✓ Đã chèn văn bản!
            </div>
            <div className="f-bar-sub" data-testid="f-bar-timer">
              {latencyMs}ms
            </div>
          </>
        )}

        {state === 'retry' && (
          <div
            className="f-bar-text"
            data-testid="f-bar-status"
            title={getFriendlyErrorMessage(errorMessage)}
          >
            {errorMessage?.includes('Audio encoding error') || errorMessage?.includes('Opus')
              ? 'Lỗi nén âm thanh'
              : 'Lỗi mạng (Audio đã lưu)'}
          </div>
        )}
      </div>

      {/* Right Actions */}
      <div className="f-bar-actions" data-testid="f-bar-actions">
        {state === 'idle' && (
          <span
            className="f-bar-sub"
            style={{
              color: 'var(--pastel-blue-text)',
              background: 'var(--pastel-blue-bg)',
              padding: '2px 6px',
              borderRadius: '4px',
              fontSize: '10px',
            }}
          >
            Groq Turbo
          </span>
        )}

        {state === 'recording' && (
          <>
            {onCancel && (
              <button
                type="button"
                className="btn-bar-pill"
                data-testid="btn-bar-cancel"
                onClick={(e) => {
                  e.stopPropagation();
                  onCancel();
                }}
              >
                Huỷ
              </button>
            )}
            {onStop && (
              <button
                type="button"
                className="btn-bar-pill accent"
                data-testid="btn-bar-stop"
                onClick={(e) => {
                  e.stopPropagation();
                  onStop();
                }}
              >
                Xong
              </button>
            )}
          </>
        )}

        {state === 'retry' && onRetry && (
          <button
            type="button"
            className="btn-bar-pill warning"
            data-testid="btn-bar-retry"
            onClick={(e) => {
              e.stopPropagation();
              onRetry();
            }}
          >
            Thử lại
          </button>
        )}
      </div>
    </div>
  );
};
