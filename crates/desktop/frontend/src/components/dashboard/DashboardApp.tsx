import React, { useEffect, useState, useCallback } from 'react';
import { Header } from './Header';
import { ApiKeySettingsCard } from './ApiKeySettingsCard';
import { HotkeySettingsCard } from './HotkeySettingsCard';
import { ActivationModeCard } from './ActivationModeCard';
import { CacheCard } from './CacheCard';
import { TranscriptionHistoryList } from './TranscriptionHistoryList';
import { safeInvoke, safeListen } from '../../utils/ipc';
import type {
  ActivationMode,
  CacheStatsDto,
  HistoryItemDto,
} from '../../types';

export const DashboardApp: React.FC = () => {
  const [apiKey, setApiKey] = useState('');
  const [hotkey, setHotkey] = useState('ctrl+space');
  const [activationMode, setActivationMode] = useState<ActivationMode>('auto_hybrid');
  const [cacheStats, setCacheStats] = useState<CacheStatsDto | null>(null);
  const [historyItems, setHistoryItems] = useState<HistoryItemDto[]>([]);

  const loadAllData = useCallback(async () => {
    try {
      const [loadedKey, loadedHotkey, loadedMode, loadedStats, loadedHistory] =
        await Promise.all([
          safeInvoke<string | null>('get_api_key').catch(() => null),
          safeInvoke<string>('get_hotkey').catch(() => 'ctrl+space'),
          safeInvoke<ActivationMode>('get_activation_mode').catch(() => 'auto_hybrid' as ActivationMode),
          safeInvoke<CacheStatsDto>('get_cache_stats').catch(() => null),
          safeInvoke<HistoryItemDto[]>('get_transcription_history').catch(() => []),
        ]);

      if (loadedKey) setApiKey(loadedKey);
      if (loadedHotkey) setHotkey(loadedHotkey);
      if (loadedMode) setActivationMode(loadedMode);
      if (loadedStats) setCacheStats(loadedStats);
      if (loadedHistory) setHistoryItems(loadedHistory);
    } catch (err) {
      console.warn('Lỗi khi tải dữ liệu khởi tạo:', err);
    }
  }, []);

  const refreshHistoryAndCache = useCallback(async () => {
    try {
      const [loadedStats, loadedHistory] = await Promise.all([
        safeInvoke<CacheStatsDto>('get_cache_stats').catch(() => null),
        safeInvoke<HistoryItemDto[]>('get_transcription_history').catch(() => []),
      ]);
      if (loadedStats) setCacheStats(loadedStats);
      if (loadedHistory) setHistoryItems(loadedHistory);
    } catch (err) {
      console.warn('Lỗi làm mới lịch sử:', err);
    }
  }, []);

  useEffect(() => {
    void loadAllData();

    let unlistenScroll: (() => void) | undefined;
    const setupListener = async () => {
      unlistenScroll = await safeListen('scroll-to-history', () => {
        const historyEl = document.getElementById('historySection');
        if (historyEl) {
          historyEl.scrollIntoView({ behavior: 'smooth' });
        }
      });
    };
    void setupListener();

    return () => {
      unlistenScroll?.();
    };
  }, [loadAllData]);

  return (
    <div className="desktop-app-container">
      <Header statusText={apiKey ? 'Hệ thống sẵn sàng' : 'Chưa nhập API Key'} />

      <main className="desktop-workspace">
        {/* Left Column: Settings Panel */}
        <section className="window-card settings-panel" aria-label="Cài đặt hệ thống">
          <div className="window-header">
            <div className="window-title">Cấu hình hệ thống</div>
            <div className="window-controls">
              <span className="window-dot close" />
              <span className="window-dot min" />
              <span className="window-dot max" />
            </div>
          </div>

          <ApiKeySettingsCard
            initialKey={apiKey}
            onKeySaved={(newKey) => setApiKey(newKey)}
          />

          <HotkeySettingsCard
            initialHotkey={hotkey}
            onHotkeyUpdated={(newHotkey) => setHotkey(newHotkey)}
          />

          <ActivationModeCard
            currentMode={activationMode}
            onModeChanged={(newMode) => setActivationMode(newMode)}
          />

          <CacheCard
            stats={cacheStats}
            onPurgeSuccess={refreshHistoryAndCache}
          />
        </section>

        {/* Right Column: Transcription History */}
        <TranscriptionHistoryList
          items={historyItems}
          onItemDeleted={refreshHistoryAndCache}
        />
      </main>
    </div>
  );
};
