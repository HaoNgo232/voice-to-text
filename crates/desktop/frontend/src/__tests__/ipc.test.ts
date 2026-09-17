import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import * as tauriCore from '@tauri-apps/api/core';
import * as tauriEvent from '@tauri-apps/api/event';
import * as tauriWindow from '@tauri-apps/api/window';
import { safeInvoke, safeListen, startWindowDrag } from '../utils/ipc';
import type { CacheStatsDto, ConnectionTestResult, HistoryItemDto, PurgeStatsDto } from '../types';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: vi.fn(),
}));

describe('IPC Wrapper Contract & Unit Tests', () => {
  const originalTauri = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;

  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    if (originalTauri !== undefined) {
      (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = originalTauri;
    } else {
      delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    }
  });

  describe('When running inside Tauri environment (__TAURI_INTERNALS__ present)', () => {
    beforeEach(() => {
      (window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> }).__TAURI_INTERNALS__ = {};
    });

    it('delegates get_api_key to tauriCore.invoke', async () => {
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce('gsk_test123');
      const result = await safeInvoke<string>('get_api_key');
      expect(tauriCore.invoke).toHaveBeenCalledWith('get_api_key', undefined);
      expect(result).toBe('gsk_test123');
    });

    it('delegates save_api_key with args to tauriCore.invoke', async () => {
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(undefined);
      await safeInvoke('save_api_key', { apiKey: 'gsk_new_secret' });
      expect(tauriCore.invoke).toHaveBeenCalledWith('save_api_key', { apiKey: 'gsk_new_secret' });
    });

    it('delegates test_groq_connection to tauriCore.invoke', async () => {
      const mockResult: ConnectionTestResult = { success: true, message: 'Connected' };
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(mockResult);
      const res = await safeInvoke<ConnectionTestResult>('test_groq_connection', { candidateKey: 'gsk_xyz' });
      expect(tauriCore.invoke).toHaveBeenCalledWith('test_groq_connection', { candidateKey: 'gsk_xyz' });
      expect(res).toEqual(mockResult);
    });

    it('delegates get_hotkey and set_hotkey', async () => {
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce('ctrl+space');
      const hotkey = await safeInvoke<string>('get_hotkey');
      expect(hotkey).toBe('ctrl+space');

      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(undefined);
      await safeInvoke('set_hotkey', { hotkey: 'alt+space' });
      expect(tauriCore.invoke).toHaveBeenCalledWith('set_hotkey', { hotkey: 'alt+space' });
    });

    it('delegates cache operations: get_cache_stats and purge_cache', async () => {
      const stats: CacheStatsDto = { file_count: 5, bytes: 5000000, megabytes: 5.0 };
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(stats);
      const resStats = await safeInvoke<CacheStatsDto>('get_cache_stats');
      expect(resStats).toEqual(stats);

      const purgeStats: PurgeStatsDto = { files_removed: 5, bytes_reclaimed: 5000000, megabytes_reclaimed: 5.0 };
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(purgeStats);
      const resPurge = await safeInvoke<PurgeStatsDto>('purge_cache');
      expect(resPurge).toEqual(purgeStats);
    });

    it('delegates transcription history IPC calls', async () => {
      const historyMock: HistoryItemDto[] = [
        {
          id: 'item-1',
          timestamp: '2026-09-17 12:00',
          timestamp_epoch_ms: 12345678,
          duration_sec: 3.5,
          transcript_text: 'Xin chào',
          has_audio: true,
          audio_size_bytes: 50000,
        },
      ];
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(historyMock);
      const history = await safeInvoke<HistoryItemDto[]>('get_transcription_history');
      expect(history).toEqual(historyMock);

      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(undefined);
      await safeInvoke('delete_history_item', { id: 'item-1' });
      expect(tauriCore.invoke).toHaveBeenCalledWith('delete_history_item', { id: 'item-1' });

      vi.mocked(tauriCore.invoke).mockResolvedValueOnce('data:audio/wav;base64,UklGR...');
      const audioData = await safeInvoke<string>('get_audio_data', { id: 'item-1' });
      expect(audioData).toBe('data:audio/wav;base64,UklGR...');
    });

    it('delegates indicator and retry IPC calls', async () => {
      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(undefined);
      await safeInvoke('retry_last_dictation');
      expect(tauriCore.invoke).toHaveBeenCalledWith('retry_last_dictation', undefined);

      vi.mocked(tauriCore.invoke).mockResolvedValueOnce(undefined);
      await safeInvoke('hide_indicator_window');
      expect(tauriCore.invoke).toHaveBeenCalledWith('hide_indicator_window', undefined);
    });

    it('safeListen registers event listener with tauriEvent.listen', async () => {
      const mockUnlisten = vi.fn();
      vi.mocked(tauriEvent.listen).mockResolvedValueOnce(mockUnlisten);

      const callback = vi.fn();
      const unlisten = await safeListen('dictation_event', callback);

      expect(tauriEvent.listen).toHaveBeenCalledWith('dictation_event', callback);
      unlisten();
      expect(mockUnlisten).toHaveBeenCalled();
    });
  });

  describe('When running outside Tauri (browser dev preview fallback)', () => {
    beforeEach(() => {
      delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    });

    it('returns mock API key on get_api_key', async () => {
      const key = await safeInvoke<string>('get_api_key');
      expect(key).toBe('gsk_mock1234567890abcdef');
    });

    it('returns mock hotkey on get_hotkey', async () => {
      const hotkey = await safeInvoke<string>('get_hotkey');
      expect(hotkey).toBe('ctrl+space');
    });

    it('returns mock cache stats on get_cache_stats', async () => {
      const stats = await safeInvoke<CacheStatsDto>('get_cache_stats');
      expect(stats.file_count).toBe(3);
      expect(stats.megabytes).toBe(1.4);
    });

    it('returns mock purge stats on purge_cache', async () => {
      const purge = await safeInvoke<PurgeStatsDto>('purge_cache');
      expect(purge.files_removed).toBe(3);
    });

    it('returns mock response on cancel_dictation and stop_dictation', async () => {
      const cancelRes = await safeInvoke('cancel_dictation');
      expect(cancelRes).toBeNull();

      const stopRes = await safeInvoke<string>('stop_dictation');
      expect(stopRes).toBe('Văn bản phiên âm mẫu.');
    });

    it('safeListen returns mock unlisten function without throwing', async () => {
      const unlisten = await safeListen('dictation_event', vi.fn());
      expect(typeof unlisten).toBe('function');
      expect(() => unlisten()).not.toThrow();
    });

    it('startWindowDrag is a no-op in the browser dev preview', async () => {
      await expect(startWindowDrag()).resolves.toBeUndefined();
      expect(tauriWindow.getCurrentWindow).not.toHaveBeenCalled();
    });
  });
});
