import React, { useEffect, useState, useRef, useCallback } from 'react';
import { DictationPill } from './DictationPill';
import { RetryToast } from './RetryToast';
import { safeInvoke, safeListen, startWindowDrag } from '../../utils/ipc';
import type { DictationEventPayload, DictationStateName, ErrorPayload } from '../../types';

export const IndicatorApp: React.FC = () => {
  const [state, setState] = useState<DictationStateName>('Idle');
  const [secondsElapsed, setSecondsElapsed] = useState(0);
  const [latencyMs, setLatencyMs] = useState<number | undefined>(undefined);
  const [transcriptSnippet, setTranscriptSnippet] = useState<string | undefined>(undefined);
  const [errorPayload, setErrorPayload] = useState<ErrorPayload | null>(null);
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
        setTranscriptSnippet(undefined);
        void safeInvoke('hide_indicator_window');
      } else if (nextState === 'SessionActive') {
        setSecondsElapsed(0);
        setTranscriptSnippet(undefined);
        sessionTimerRef.current = setInterval(() => {
          setSecondsElapsed((prev) => prev + 1);
        }, 1000);
      } else if (nextState === 'Transcribing') {
        // Transcribing state
      } else if (nextState === 'Success') {
        const payloadObj = 'payload' in eventPayload ? eventPayload.payload : undefined;
        const latency = payloadObj?.latency_ms ?? eventPayload.latency_ms;
        const snippet = payloadObj?.transcript_snippet ?? eventPayload.transcript_snippet;
        setLatencyMs(latency);
        setTranscriptSnippet(snippet);

        // Auto-hide after 1.5 seconds
        autoHideTimerRef.current = setTimeout(async () => {
          setState('Idle');
          await safeInvoke('hide_indicator_window');
        }, 1500);
      } else if (nextState === 'Error') {
        const payloadObj = 'payload' in eventPayload ? eventPayload.payload : undefined;
        const err = payloadObj?.error_message ?? eventPayload.error_message ?? 'Lỗi không xác định khi kết nối STT.';
        const dur = payloadObj?.buffer_duration_sec ?? eventPayload.buffer_duration_sec ?? 0;
        const partial = payloadObj?.partial_transcript ?? eventPayload.partial_transcript;

        setErrorPayload({
          error_message: err,
          buffer_duration_sec: dur,
          partial_transcript: partial,
        });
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

  const handleCancel = useCallback(async () => {
    clearAllTimers();
    setState('Idle');
    setShowToast(false);
    try {
      await safeInvoke('cancel_dictation');
    } catch {
      await safeInvoke('hide_indicator_window');
    }
  }, [clearAllTimers]);

  const handleStop = useCallback(async () => {
    clearAllTimers();
    setState('Transcribing');
    try {
      await safeInvoke('stop_dictation');
    } catch (err) {
      handleStateChange({
        state: 'Error',
        payload: {
          error_message: String(err),
          buffer_duration_sec: secondsElapsed,
        },
      });
    }
  }, [clearAllTimers, handleStateChange, secondsElapsed]);

  // Listen to Escape key on window
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        void handleCancel();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [handleCancel]);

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
          buffer_duration_sec: errorPayload?.buffer_duration_sec ?? 0,
        },
      });
    }
  };

  const handleCloseToast = async () => {
    await handleCancel();
  };

  return (
    <div className="pill-container">
      {showToast && errorPayload && (
        <RetryToast
          error={errorPayload}
          onRetry={handleRetry}
          onClose={handleCloseToast}
        />
      )}

      <div className="pill-interactive-wrapper">
        <DictationPill
          state={state}
          secondsElapsed={secondsElapsed}
          latencyMs={latencyMs}
          transcriptSnippet={transcriptSnippet}
          hotkey={hotkey}
          errorMessage={errorPayload?.error_message}
          onStop={handleStop}
          onCancel={handleCancel}
          onDragStart={() => {
            void startWindowDrag();
          }}
        />
      </div>
    </div>
  );
};
