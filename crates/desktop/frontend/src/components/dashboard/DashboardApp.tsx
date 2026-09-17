import React, { useEffect, useState, useCallback } from 'react';
import { Header } from './Header';
import { ApiKeySettingsCard } from './ApiKeySettingsCard';
import { HotkeySettingsCard } from './HotkeySettingsCard';
import { ActivationModeCard } from './ActivationModeCard';
import { CacheCard } from './CacheCard';
import { TranscriptionHistoryList } from './TranscriptionHistoryList';
import { GearIcon } from '../icons';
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
    <div className="desktop-app-container w-full min-h-screen flex flex-col bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Header statusText={apiKey ? 'Clipboard Paste Injection' : 'Chưa nhập API Key'} isOnline={!!apiKey} />

      <main className="desktop-workspace w-full flex-1 px-6 py-6 lg:px-8 grid grid-cols-1 lg:grid-cols-[400px_1fr] xl:grid-cols-[420px_1fr] gap-6">
        {/* Left Column: Settings Panel */}
        <section className="window-card flex flex-col h-fit" aria-label="Cấu hình Dictation">
          <div className="window-header flex items-center justify-between px-4 py-3 bg-[var(--bg-surface-elevated)] border-b border-[var(--border-subtle)]">
            <div className="window-title flex items-center gap-2 text-[13px] font-semibold tracking-tight text-[var(--text-primary)]">
              <GearIcon width={14} height={14} className="text-[var(--text-secondary)]" />
              <span>Cấu hình Dictation</span>
            </div>
            <div className="window-controls flex items-center gap-1.5">
              <span className="window-dot close w-2.5 h-2.5 rounded-full border" style={{ background: '#FF5F56', borderColor: '#E0443E' }} />
              <span className="window-dot min w-2.5 h-2.5 rounded-full border" style={{ background: '#FFBD2E', borderColor: '#DEA123' }} />
              <span className="window-dot max w-2.5 h-2.5 rounded-full border" style={{ background: '#27C93F', borderColor: '#1AAB29' }} />
            </div>
          </div>

          <div className="settings-panel p-5 flex flex-col gap-5">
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
          </div>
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
