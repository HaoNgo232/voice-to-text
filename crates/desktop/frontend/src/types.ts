/**
 * Tauri IPC Data Transfer Objects & Event Types
 */

export interface ConnectionTestResult {
  success: boolean;
  message: string;
}

export interface HistoryItemDto {
  id: string;
  timestamp: string;
  timestamp_epoch_ms: number;
  duration_sec: number;
  transcript_text: string;
  has_audio: boolean;
  audio_size_bytes?: number | null;
  timestamp_formatted?: string;
}

export interface CacheStatsDto {
  file_count: number;
  bytes: number;
  megabytes: number;
}

export interface PurgeStatsDto {
  files_removed: number;
  bytes_reclaimed: number;
  megabytes_reclaimed: number;
}

export type ActivationMode = 'auto_hybrid' | 'push_to_talk' | 'toggle';

export interface SuccessPayload {
  latency_ms: number;
  transcript_snippet: string;
}

export interface ErrorPayload {
  error_message: string;
  buffer_duration_sec: number;
  partial_transcript?: string;
}

export type DictationStateName =
  | 'Idle'
  | 'SessionActive'
  | 'Transcribing'
  | 'Success'
  | 'Error';

export type DictationEventPayload =
  | { state: 'Idle'; payload?: undefined }
  | { state: 'SessionActive'; payload?: undefined }
  | { state: 'Transcribing'; payload?: undefined }
  | {
      state: 'Success';
      payload?: SuccessPayload;
      latency_ms?: number;
      transcript_snippet?: string;
    }
  | {
      state: 'Error';
      payload?: ErrorPayload;
      error_message?: string;
      buffer_duration_sec?: number;
      partial_transcript?: string;
    };

/**
 * Android Accessibility Floating Bar State types
 */
export type AndroidFloatingBarState =
  | 'idle'
  | 'recording'
  | 'transcribing'
  | 'injected'
  | 'retry';

export interface AndroidOverlayBounds {
  is_visible: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  keyboard_top_edge: number;
}

export interface AndroidKeyboardState {
  is_visible: boolean;
  height_px: number;
  bounding_top: number;
}

