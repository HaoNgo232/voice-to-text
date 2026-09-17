import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn, type EventCallback } from '@tauri-apps/api/event';

export function isTauriContext(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauriContext()) {
    return await tauriInvoke<T>(cmd, args);
  }
  console.log(`[Tauri Mock Invoke] ${cmd}`, args);

  // Provide mock responses for dev browser preview
  switch (cmd) {
    case 'get_api_key':
      return 'gsk_mock1234567890abcdef' as T;
    case 'test_groq_connection':
      return { success: true, message: 'Mock STT connection OK' } as T;
    case 'get_hotkey':
      return 'ctrl+space' as T;
    case 'get_activation_mode':
      return 'auto_hybrid' as T;
    case 'get_cache_stats':
      return { file_count: 3, bytes: 1450000, megabytes: 1.4 } as T;
    case 'purge_cache':
      return { files_removed: 3, bytes_reclaimed: 1450000, megabytes_reclaimed: 1.4 } as T;
    case 'get_transcription_history':
      return [
        {
          id: 'mock-1',
          timestamp: '2026-09-17 14:00',
          timestamp_epoch_ms: Date.now() - 3600000,
          duration_sec: 4.2,
          transcript_text: 'Xin chào, đây là bản thử nghiệm chuyển giọng nói thành văn bản trên desktop.',
          has_audio: true,
          audio_size_bytes: 142000,
        },
        {
          id: 'mock-2',
          timestamp: '2026-09-17 13:45',
          timestamp_epoch_ms: Date.now() - 7200000,
          duration_sec: 2.1,
          transcript_text: 'Hệ thống đã hoạt động ổn định với độ trễ thấp.',
          has_audio: false,
          audio_size_bytes: null,
        }
      ] as T;
    case 'cancel_dictation':
      return null as T;
    case 'stop_dictation':
      return 'Văn bản phiên âm mẫu.' as T;
    default:
      return null as T;
  }
}

export async function safeListen<T>(event: string, callback: EventCallback<T>): Promise<UnlistenFn> {
  if (isTauriContext()) {
    return await tauriListen<T>(event, callback);
  }
  console.log(`[Tauri Mock Listen] Attached listener for ${event}`);
  return () => {
    console.log(`[Tauri Mock Unlisten] Detached listener for ${event}`);
  };
}
