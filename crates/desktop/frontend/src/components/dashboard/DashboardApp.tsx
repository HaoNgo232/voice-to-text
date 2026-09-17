import React, { useEffect, useState, useCallback } from 'react';
import { Header } from './Header';
import { ApiKeySettingsCard } from './ApiKeySettingsCard';
import { HotkeySettingsCard } from './HotkeySettingsCard';
import { ActivationModeCard } from './ActivationModeCard';
import { CacheCard } from './CacheCard';
import { TranscriptionHistoryList } from './TranscriptionHistoryList';
import { MobileSettingsView } from '../mobile/MobileSettingsView';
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
  const [showMobilePreview, setShowMobilePreview] = useState<boolean>(false);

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
    <div className="desktop-app-container w-full h-screen overflow-hidden flex flex-col bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Header
        statusText={apiKey ? 'Clipboard Paste Injection' : 'Chưa nhập API Key'}
        isOnline={!!apiKey}
        onToggleMobileView={() => setShowMobilePreview((prev) => !prev)}
        isMobileViewActive={showMobilePreview}
      />

      {showMobilePreview ? (
        <div className="flex-1 overflow-y-auto flex items-center justify-center p-4 sm:p-6 bg-[var(--bg-canvas)]">
          <div
            className="w-full max-w-[380px] h-[680px] max-h-[90vh] bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[20px] shadow-lg overflow-hidden flex flex-col"
            data-testid="mobile-phone-preview"
          >
            <MobileSettingsView
              onBack={() => setShowMobilePreview(false)}
              initialHistory={historyItems}
              initialCacheStats={cacheStats}
            />
          </div>
        </div>
      ) : (
        <main className="desktop-workspace w-full max-w-[1440px] mx-auto flex-1 min-h-0 pt-6 sm:pt-7 lg:pt-8 px-5 sm:px-6 lg:px-8 pb-6 sm:pb-7 lg:pb-8 grid grid-cols-1 lg:grid-cols-[380px_1fr] gap-5 sm:gap-6 overflow-y-auto lg:overflow-hidden items-start">
        {/* Left Column: Settings Panel */}
        <section className="window-card flex flex-col h-auto self-start" aria-label="Cấu hình Dictation">
          <div className="window-header flex items-center justify-between px-5 py-3.5 bg-[var(--bg-surface-elevated)] border-b border-[var(--border-subtle)] min-h-[46px]">
            <div className="window-title flex items-center gap-2 text-[13px] font-semibold tracking-tight text-[var(--text-primary)]">
              <GearIcon width={14} height={14} className="text-[var(--text-secondary)]" />
              <span>Cấu hình Dictation</span>
            </div>
          </div>

          <div className="settings-panel flex-1 p-5 flex flex-col gap-5">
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
      )}
    </div>
  );
};
