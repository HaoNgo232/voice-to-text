import React, { useEffect, useState, useRef, useCallback } from 'react';
import { DictationPill } from './DictationPill';
import { RetryToast } from './RetryToast';
import { safeInvoke, safeListen } from '../../utils/ipc';
import type { DictationEventPayload, DictationStateName } from '../../types';

export const IndicatorApp: React.FC = () => {
  const [state, setState] = useState<DictationStateName>('Idle');
  const [secondsElapsed, setSecondsElapsed] = useState(0);
  const [latencyMs, setLatencyMs] = useState<number | undefined>(undefined);
  const [errorMessage, setErrorMessage] = useState('');
  const [bufferDurationSec, setBufferDurationSec] = useState<number | undefined>(undefined);
  const [partialTranscript, setPartialTranscript] = useState<string | undefined>(undefined);
  const [hotkey, setHotkey] = useState('Ctrl+Space');
  const [showToast, setShowToast] = useState(false);

  const autoHideTimerRef = useRef<NodeJS.Timeout | null>(null);
  const sessionTimerRef = useRef<NodeJS.Timeout | null>(null);

  // Clear timers helper
  const clearAllTimers = useCallback(() => {
    if (autoHideTimerRef.current) {
      clearTimeout(autoHideTimerRef.current);
      autoHideTimerRef.current = null;
    }
    if (sessionTimerRef.current) {
      clearInterval(sessionTimerRef.current);
      sessionTimerRef.current = null;
    }
  }, []);

  const handleStateChange = useCallback(
    (eventPayload: DictationEventPayload) => {
      if (!eventPayload || !eventPayload.state) return;
      const nextState = eventPayload.state;
      setState(nextState);
      clearAllTimers();

      if (nextState !== 'Error') {
        setShowToast(false);
      }

      if (nextState === 'Idle') {
        setSecondsElapsed(0);
        void safeInvoke('hide_indicator_window');
      } else if (nextState === 'SessionActive') {
        setSecondsElapsed(0);
        sessionTimerRef.current = setInterval(() => {
          setSecondsElapsed((prev) => prev + 1);
        }, 1000);
      } else if (nextState === 'Transcribing') {
        // Transcribing state
      } else if (nextState === 'Success') {
        const payloadObj = 'payload' in eventPayload ? eventPayload.payload : undefined;
        const latency = payloadObj?.latency_ms ?? eventPayload.latency_ms;
        setLatencyMs(latency);

        // Auto-hide after 1.5 seconds
        autoHideTimerRef.current = setTimeout(async () => {
          setState('Idle');
          await safeInvoke('hide_indicator_window');
        }, 1500);
      } else if (nextState === 'Error') {
        const payloadObj = 'payload' in eventPayload ? eventPayload.payload : undefined;
        const err = payloadObj?.error_message ?? eventPayload.error_message ?? 'Lỗi không xác định khi kết nối STT.';
        const dur = payloadObj?.buffer_duration_sec ?? eventPayload.buffer_duration_sec;
        const partial = payloadObj?.partial_transcript ?? eventPayload.partial_transcript;

        setErrorMessage(err);
        setBufferDurationSec(dur);
        setPartialTranscript(partial);
        setShowToast(true);
      }
    },
    [clearAllTimers]
  );

  // Fetch initial hotkey & attach listeners
  useEffect(() => {
    void safeInvoke<string>('get_hotkey')
      .then((hk) => {
        if (hk) setHotkey(hk);
      })
      .catch(() => {});

    let unlistenStateChanged: (() => void) | undefined;
    let unlistenDictationEvent: (() => void) | undefined;

    const setupListeners = async () => {
      unlistenStateChanged = await safeListen<DictationEventPayload>(
        'dictation-state-changed',
        (event) => {
          handleStateChange(event.payload);
        }
      );

      unlistenDictationEvent = await safeListen<DictationEventPayload>(
        'dictation_event',
        (event) => {
          handleStateChange(event.payload);
        }
      );
    };

    void setupListeners();

    // Expose dev testing helper on window
    (window as unknown as { setIndicatorState: typeof handleStateChange }).setIndicatorState =
      handleStateChange;

    return () => {
      clearAllTimers();
      unlistenStateChanged?.();
      unlistenDictationEvent?.();
    };
  }, [handleStateChange, clearAllTimers]);

  const handleRetry = async () => {
    setShowToast(false);
    setState('Transcribing');
    try {
      await safeInvoke('retry_last_dictation');
    } catch (err) {
      handleStateChange({
        state: 'Error',
        payload: {
          error_message: String(err),
          buffer_duration_sec: bufferDurationSec ?? 0,
        },
      });
    }
  };

  const handleCloseToast = async () => {
    setShowToast(false);
    await safeInvoke('hide_indicator_window');
  };

  return (
    <div className="pill-container">
      {showToast && (
        <RetryToast
          errorMessage={errorMessage}
          bufferDurationSec={bufferDurationSec}
          partialTranscript={partialTranscript}
          onRetry={handleRetry}
          onClose={handleCloseToast}
        />
      )}

      <div className="pill-interactive-wrapper">
        <DictationPill
          state={state}
          secondsElapsed={secondsElapsed}
          latencyMs={latencyMs}
          hotkey={hotkey}
        />
      </div>
    </div>
  );
};
