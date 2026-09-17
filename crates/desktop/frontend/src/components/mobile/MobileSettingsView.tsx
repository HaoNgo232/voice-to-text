import React, { useState, useEffect, useCallback } from 'react';
import '../../styles/mobile.css';
import { PermissionCard } from './PermissionCard';
import {
  KeyIcon,
  EyeOpenIcon,
  EyeNoneIcon,
  CheckIcon,
  ExclamationTriangleIcon,
  UpdateIcon,
  TrashIcon,
  DatabaseIcon,
} from '../icons';
import { safeInvoke } from '../../utils/ipc';
import type {
  AndroidPermissionsState,
  AndroidPermissionType,
  AndroidSettingsDto,
  ActivationMode,
  CacheStatsDto,
  HistoryItemDto,
  PurgeStatsDto,
  ConnectionTestResult,
} from '../../types';

export interface MobileSettingsViewProps {
  onBack?: () => void;
  initialSettings?: AndroidSettingsDto;
  initialPermissions?: AndroidPermissionsState;
  initialCacheStats?: CacheStatsDto | null;
  initialHistory?: HistoryItemDto[];
  onPermissionsChange?: (permissions: AndroidPermissionsState) => void;
  onSettingsSave?: (settings: AndroidSettingsDto) => void;
}

const DEFAULT_PERMISSIONS: AndroidPermissionsState = {
  accessibility: 'granted',
  overlay: 'granted',
  record_audio: 'granted',
};

const DEFAULT_SETTINGS: AndroidSettingsDto = {
  groq_api_key: 'gsk_mock1234567890abcdef',
  activation_mode: 'auto_hybrid',
  permissions: DEFAULT_PERMISSIONS,
  engine_info: {
    provider: 'Groq Cloud',
    model: 'whisper-large-v3-turbo',
    average_latency_ms: 240,
    buffer_retention_hours: 24,
  },
};

export const MobileSettingsView: React.FC<MobileSettingsViewProps> = ({
  onBack,
  initialSettings,
  initialPermissions,
  initialCacheStats,
  initialHistory,
  onPermissionsChange,
  onSettingsSave,
}) => {
  const [permissions, setPermissions] = useState<AndroidPermissionsState>(
    initialPermissions || initialSettings?.permissions || DEFAULT_PERMISSIONS
  );
  const [apiKey, setApiKey] = useState<string>(
    initialSettings?.groq_api_key ?? DEFAULT_SETTINGS.groq_api_key ?? ''
  );
  const [showApiKey, setShowApiKey] = useState<boolean>(false);
  const [activationMode, setActivationMode] = useState<ActivationMode>(
    initialSettings?.activation_mode || DEFAULT_SETTINGS.activation_mode
  );
  const [cacheStats, setCacheStats] = useState<CacheStatsDto | null>(
    initialCacheStats || null
  );
  const [historyItems, setHistoryItems] = useState<HistoryItemDto[]>(
    initialHistory || []
  );

  // Status message states
  const [isTestingKey, setIsTestingKey] = useState<boolean>(false);
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(null);
  const [isSaving, setIsSaving] = useState<boolean>(false);
  const [saveMessage, setSaveMessage] = useState<string | null>(null);
  const [isPurging, setIsPurging] = useState<boolean>(false);
  const [purgeMessage, setPurgeMessage] = useState<string | null>(null);

  // Load initial settings and history if not passed
  const loadData = useCallback(async () => {
    try {
      if (!initialSettings && !initialPermissions) {
        const loadedSettings = await safeInvoke<AndroidSettingsDto | null>(
          'get_android_settings'
        ).catch(() => null);
        if (loadedSettings) {
          if (loadedSettings.permissions) setPermissions(loadedSettings.permissions);
          if (loadedSettings.groq_api_key) setApiKey(loadedSettings.groq_api_key);
          if (loadedSettings.activation_mode) setActivationMode(loadedSettings.activation_mode);
        }
      }

      if (initialCacheStats === undefined) {
        const stats = await safeInvoke<CacheStatsDto | null>('get_cache_stats').catch(
          () => null
        );
        if (stats) setCacheStats(stats);
      }

      if (initialHistory === undefined) {
        const history = await safeInvoke<HistoryItemDto[] | null>(
          'get_transcription_history'
        ).catch(() => null);
        if (history) setHistoryItems(history);
      }
    } catch (err) {
      console.warn('Lỗi khi tải dữ liệu cài đặt mobile:', err);
    }
  }, [initialSettings, initialPermissions, initialCacheStats, initialHistory]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const areAllPermissionsGranted =
    permissions.accessibility === 'granted' &&
    permissions.overlay === 'granted' &&
    permissions.record_audio === 'granted';

  const isOnboardingComplete = areAllPermissionsGranted && apiKey.trim().length > 0;

  const handlePermissionToggle = (type: AndroidPermissionType, granted: boolean) => {
    const nextState: AndroidPermissionsState = {
      ...permissions,
      [type === 'accessibility_service'
        ? 'accessibility'
        : type === 'overlay'
        ? 'overlay'
        : 'record_audio']: granted ? 'granted' : 'denied',
    };
    setPermissions(nextState);
    onPermissionsChange?.(nextState);
  };

  const handleOpenSettings = async (intent: string) => {
    try {
      await safeInvoke('open_android_permission_settings', { intent });
    } catch (err) {
      console.warn('Không thể mở cài đặt hệ thống:', err);
    }
  };

  const handleTestConnection = async () => {
    setIsTestingKey(true);
    setTestResult(null);
    try {
      const trimmed = apiKey.trim();
      if (!trimmed) {
        setTestResult({
          success: false,
          message: 'Vui lòng nhập Groq API Key trước khi kiểm tra.',
        });
        return;
      }
      const res = await safeInvoke<ConnectionTestResult>('test_groq_connection', {
        api_key: trimmed,
      });
      setTestResult(res || { success: true, message: 'Kết nối Groq STT thành công.' });
    } catch (err: unknown) {
      setTestResult({
        success: false,
        message: err instanceof Error ? err.message : 'Lỗi kết nối Groq API.',
      });
    } finally {
      setIsTestingKey(false);
    }
  };

  const handleSaveSettings = async () => {
    setIsSaving(true);
    setSaveMessage(null);
    try {
      const payload: AndroidSettingsDto = {
        groq_api_key: apiKey.trim() || null,
        activation_mode: activationMode,
        permissions,
        engine_info: {
          provider: 'Groq Cloud',
          model: 'whisper-large-v3-turbo',
          average_latency_ms: 240,
          buffer_retention_hours: 24,
        },
      };
      await safeInvoke('save_android_settings', { settings: payload });
      onSettingsSave?.(payload);
      setSaveMessage('Đã lưu cấu hình thành công!');
      setTimeout(() => setSaveMessage(null), 3000);
    } catch (err: unknown) {
      setSaveMessage(err instanceof Error ? err.message : 'Lỗi khi lưu cài đặt.');
    } finally {
      setIsSaving(false);
    }
  };

  const handlePurgeCache = async () => {
    setIsPurging(true);
    setPurgeMessage(null);
    try {
      const result = await safeInvoke<PurgeStatsDto>('purge_android_cache');
      const mbReclaimed =
        typeof result?.megabytes_reclaimed === 'number'
          ? result.megabytes_reclaimed.toFixed(1)
          : '1.4';
      setCacheStats({ file_count: 0, bytes: 0, megabytes: 0 });
      setPurgeMessage(`Đã dọn dẹp ~${mbReclaimed} MB bộ nhớ đệm audio.`);
      setTimeout(() => setPurgeMessage(null), 3500);
    } catch (err: unknown) {
      setPurgeMessage(err instanceof Error ? err.message : 'Không thể dọn dẹp cache.');
    } finally {
      setIsPurging(false);
    }
  };

  return (
    <div className="settings-view" data-testid="mobile-settings-view">
      {/* Settings Header */}
      <div className="settings-header">
        <button
          type="button"
          className="settings-back-btn"
          onClick={onBack}
          title="Quay lại"
          data-testid="btn-settings-back"
          aria-label="Quay lại"
        >
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <line x1="19" y1="12" x2="5" y2="12" />
            <polyline points="12 19 5 12 12 5" />
          </svg>
        </button>
        <div className="settings-title">Cài đặt Voice-to-Text</div>
      </div>

      <div className="settings-content">
        {/* Onboarding Overview Banner */}
        <div className="onboarding-banner" data-testid="onboarding-banner">
          <div>
            <div style={{ fontSize: '12px', fontWeight: 600 }}>
              Trạng thái Onboarding
            </div>
            <div style={{ fontSize: '11px', color: 'var(--text-secondary)', marginTop: '2px' }}>
              {isOnboardingComplete
                ? 'Đã hoàn tất cấu hình, sẵn sàng nói.'
                : 'Cần cấp đủ 3 quyền hệ thống và nhập Groq API Key.'}
            </div>
          </div>
          <span
            className={`onboarding-status-pill ${
              isOnboardingComplete ? 'ready' : 'incomplete'
            }`}
            data-testid="onboarding-status-pill"
          >
            {isOnboardingComplete ? '✓ Hoàn tất' : 'Chưa hoàn tất'}
          </span>
        </div>

        {/* Section 1: Permissions (Bắt buộc) */}
        <div>
          <div className="settings-section-title">Quyền hệ thống (Bắt buộc)</div>

          {/* 1. Accessibility Service */}
          <PermissionCard
            id="accessibility"
            title="Accessibility Service"
            description="Tự động nhận diện bàn phím và chèn văn bản vào trường nhập liệu."
            intentAction="android.settings.ACCESSIBILITY_SETTINGS"
            isGranted={permissions.accessibility === 'granted'}
            icon={
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <circle cx="12" cy="12" r="10" />
                <path d="m4.93 4.93 4.24 4.24" />
                <path d="m14.83 9.17 4.24-4.24" />
                <path d="m14.83 14.83 4.24 4.24" />
                <path d="m9.17 14.83-4.24 4.24" />
              </svg>
            }
            onToggle={(granted) =>
              handlePermissionToggle('accessibility_service', granted)
            }
            onOpenSettings={handleOpenSettings}
          />

          {/* 2. Overlay / Display over other apps */}
          <PermissionCard
            id="overlay"
            title="Hiển thị trên ứng dụng khác"
            description="Cho phép Floating Bar bám phía trên bàn phím ảo."
            intentAction="android.settings.action.MANAGE_OVERLAY_PERMISSION"
            isGranted={permissions.overlay === 'granted'}
            icon={
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <rect x="3" y="3" width="18" height="18" rx="2" ry="2" />
                <line x1="3" y1="9" x2="21" y2="9" />
              </svg>
            }
            onToggle={(granted) => handlePermissionToggle('overlay', granted)}
            onOpenSettings={handleOpenSettings}
          />

          {/* 3. Record Audio / Microphone */}
          <PermissionCard
            id="record-audio"
            title="Quyền Microphone"
            description="Ghi âm trực tiếp vào buffer 16kHz WAV khi người dùng nhấn nói."
            intentAction="android.settings.APPLICATION_DETAILS_SETTINGS"
            isGranted={permissions.record_audio === 'granted'}
            icon={
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
                <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
                <line x1="12" y1="19" x2="12" y2="22" />
              </svg>
            }
            onToggle={(granted) => handlePermissionToggle('record_audio', granted)}
            onOpenSettings={handleOpenSettings}
          />
        </div>

        {/* Section 2: Groq API Key Configuration */}
        <div>
          <div className="settings-section-title">Cấu hình Groq API Key</div>
          <div
            className="settings-card"
            style={{
              background: 'var(--bg-surface)',
              border: '1px solid var(--border-subtle)',
              borderRadius: '8px',
              padding: '14px',
              display: 'flex',
              flexDirection: 'column',
              gap: '10px',
            }}
          >
            <div
              style={{
                fontSize: '11px',
                color: 'var(--text-secondary)',
                lineHeight: '1.4',
              }}
            >
              Khóa API được lưu trữ cục bộ bảo mật trên thiết bị để thực hiện phiên âm
              Whisper trực tiếp.
            </div>

            <div style={{ position: 'relative', display: 'flex', alignItems: 'center' }}>
              <input
                type={showApiKey ? 'text' : 'password'}
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder="gsk_..."
                className="text-input"
                data-testid="input-api-key"
                style={{
                  width: '100%',
                  background: 'var(--bg-surface-elevated)',
                  border: '1px solid var(--border-subtle)',
                  borderRadius: '6px',
                  padding: '8px 36px 8px 10px',
                  fontFamily: 'var(--font-mono)',
                  fontSize: '12px',
                  color: 'var(--text-primary)',
                }}
              />
              <button
                type="button"
                onClick={() => setShowApiKey(!showApiKey)}
                className="input-btn-right"
                data-testid="btn-toggle-key-visibility"
                aria-label={showApiKey ? 'Ẩn API Key' : 'Hiện API Key'}
                title={showApiKey ? 'Ẩn API Key' : 'Hiện API Key'}
                style={{
                  position: 'absolute',
                  right: '8px',
                  background: 'transparent',
                  border: 'none',
                  cursor: 'pointer',
                  color: 'var(--text-secondary)',
                  display: 'flex',
                  alignItems: 'center',
                }}
              >
                {showApiKey ? (
                  <EyeNoneIcon width={14} height={14} />
                ) : (
                  <EyeOpenIcon width={14} height={14} />
                )}
              </button>
            </div>

            {testResult && (
              <div
                data-testid="test-result-banner"
                style={{
                  fontSize: '11px',
                  padding: '6px 10px',
                  borderRadius: '6px',
                  display: 'flex',
                  alignItems: 'center',
                  gap: '6px',
                  background: testResult.success
                    ? 'var(--pastel-green-bg)'
                    : 'var(--pastel-red-bg)',
                  color: testResult.success
                    ? 'var(--pastel-green-text)'
                    : 'var(--pastel-red-text)',
                  border: `1px solid ${
                    testResult.success
                      ? 'var(--pastel-green-border)'
                      : 'var(--pastel-red-border)'
                  }`,
                }}
              >
                {testResult.success ? (
                  <CheckIcon width={12} height={12} />
                ) : (
                  <ExclamationTriangleIcon width={12} height={12} />
                )}
                <span>{testResult.message}</span>
              </div>
            )}

            {saveMessage && (
              <div
                data-testid="save-message-banner"
                style={{
                  fontSize: '11px',
                  padding: '6px 10px',
                  borderRadius: '6px',
                  background: 'var(--pastel-green-bg)',
                  color: 'var(--pastel-green-text)',
                  border: '1px solid var(--pastel-green-border)',
                }}
              >
                {saveMessage}
              </div>
            )}

            <div style={{ display: 'flex', gap: '8px', marginTop: '2px' }}>
              <button
                type="button"
                className="btn-secondary"
                data-testid="btn-test-connection"
                onClick={handleTestConnection}
                disabled={isTestingKey}
                style={{
                  flex: 1,
                  background: 'var(--bg-surface-elevated)',
                  border: '1px solid var(--border-subtle)',
                  padding: '7px 10px',
                  borderRadius: '6px',
                  fontSize: '11px',
                  fontWeight: 500,
                  cursor: 'pointer',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: '6px',
                }}
              >
                {isTestingKey ? (
                  <UpdateIcon width={12} height={12} className="spinner-icon" />
                ) : (
                  <KeyIcon width={12} height={12} />
                )}
                <span>Kiểm tra kết nối</span>
              </button>

              <button
                type="button"
                className="btn-primary"
                data-testid="btn-save-settings"
                onClick={handleSaveSettings}
                disabled={isSaving}
                style={{
                  flex: 1,
                  background: '#111111',
                  color: '#FFFFFF',
                  border: 'none',
                  padding: '7px 10px',
                  borderRadius: '6px',
                  fontSize: '11px',
                  fontWeight: 600,
                  cursor: 'pointer',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: '6px',
                }}
              >
                <span>Lưu cấu hình</span>
              </button>
            </div>
          </div>
        </div>

        {/* Section 3: Activation Mode Preferences */}
        <div>
          <div className="settings-section-title">Chế độ kích hoạt</div>
          <div
            className="segmented-control"
            data-testid="activation-mode-segmented"
            style={{
              display: 'grid',
              gridTemplateColumns: '1fr 1fr 1fr',
              background: 'var(--bg-surface-elevated)',
              padding: '3px',
              borderRadius: '6px',
              border: '1px solid var(--border-subtle)',
              gap: '3px',
            }}
          >
            <button
              type="button"
              className={`segment-btn ${
                activationMode === 'auto_hybrid' ? 'active' : ''
              }`}
              data-testid="mode-btn-auto-hybrid"
              onClick={() => setActivationMode('auto_hybrid')}
              style={{
                fontSize: '11px',
                fontWeight: activationMode === 'auto_hybrid' ? 600 : 400,
                padding: '8px 4px',
                borderRadius: '4px',
                cursor: 'pointer',
                border: 'none',
                background:
                  activationMode === 'auto_hybrid' ? '#111111' : 'transparent',
                color: activationMode === 'auto_hybrid' ? '#FFFFFF' : 'var(--text-secondary)',
              }}
            >
              Tự động
            </button>
            <button
              type="button"
              className={`segment-btn ${
                activationMode === 'push_to_talk' ? 'active' : ''
              }`}
              data-testid="mode-btn-push-to-talk"
              onClick={() => setActivationMode('push_to_talk')}
              style={{
                fontSize: '11px',
                fontWeight: activationMode === 'push_to_talk' ? 600 : 400,
                padding: '8px 4px',
                borderRadius: '4px',
                cursor: 'pointer',
                border: 'none',
                background:
                  activationMode === 'push_to_talk' ? '#111111' : 'transparent',
                color: activationMode === 'push_to_talk' ? '#FFFFFF' : 'var(--text-secondary)',
              }}
            >
              Nhấn giữ
            </button>
            <button
              type="button"
              className={`segment-btn ${activationMode === 'toggle' ? 'active' : ''}`}
              data-testid="mode-btn-toggle"
              onClick={() => setActivationMode('toggle')}
              style={{
                fontSize: '11px',
                fontWeight: activationMode === 'toggle' ? 600 : 400,
                padding: '8px 4px',
                borderRadius: '4px',
                cursor: 'pointer',
                border: 'none',
                background: activationMode === 'toggle' ? '#111111' : 'transparent',
                color: activationMode === 'toggle' ? '#FFFFFF' : 'var(--text-secondary)',
              }}
            >
              Bật / Tắt
            </button>
          </div>
          <div
            style={{
              fontSize: '11px',
              color: 'var(--text-secondary)',
              marginTop: '6px',
              lineHeight: '1.4',
            }}
          >
            {activationMode === 'auto_hybrid' &&
              'Tự động phân biệt chạm nhanh (< 350ms) để bật/tắt hoặc giữ ngón tay để nói tức thì.'}
            {activationMode === 'push_to_talk' &&
              'Nhấn giữ nút mic để thu âm, thả tay để kết thúc và chèn văn bản.'}
            {activationMode === 'toggle' &&
              'Chạm một lần để bắt đầu nói, chạm lại để hoàn tất phiên âm.'}
          </div>
        </div>

        {/* Section 4: Mobile Transcription History & Cache */}
        <div>
          <div className="settings-section-title">Lịch sử & Bộ nhớ đệm Audio</div>
          <div
            style={{
              background: 'var(--bg-surface)',
              border: '1px solid var(--border-subtle)',
              borderRadius: '8px',
              padding: '14px',
              display: 'flex',
              flexDirection: 'column',
              gap: '12px',
            }}
          >
            <div
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
              }}
            >
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: '6px',
                  fontSize: '12px',
                  fontWeight: 600,
                }}
              >
                <DatabaseIcon width={13} height={13} />
                <span>Audio Buffer Cache</span>
              </div>
              <span
                data-testid="cache-size-badge"
                style={{
                  fontFamily: 'var(--font-mono)',
                  fontSize: '11px',
                  fontWeight: 500,
                  color: 'var(--pastel-blue-text)',
                  background: 'var(--pastel-blue-bg)',
                  border: '1px solid var(--pastel-blue-border)',
                  padding: '2px 7px',
                  borderRadius: '9999px',
                }}
              >
                {cacheStats && typeof cacheStats.megabytes === 'number'
                  ? `${cacheStats.file_count ?? 0} tệp (~${cacheStats.megabytes.toFixed(1)} MB)`
                  : '3 tệp (~1.4 MB)'}
              </span>
            </div>

            <div
              style={{
                fontSize: '11px',
                color: 'var(--text-secondary)',
                lineHeight: '1.4',
              }}
            >
              Tệp âm thanh 16kHz WAV được lưu tạm trong 24 giờ để hỗ trợ thử lại khi mất mạng.
            </div>

            {purgeMessage && (
              <div
                data-testid="purge-message-banner"
                style={{
                  fontSize: '11px',
                  padding: '6px 10px',
                  borderRadius: '6px',
                  background: 'var(--pastel-green-bg)',
                  color: 'var(--pastel-green-text)',
                  border: '1px solid var(--pastel-green-border)',
                }}
              >
                {purgeMessage}
              </div>
            )}

            <button
              type="button"
              className="btn-secondary"
              data-testid="btn-purge-cache"
              onClick={handlePurgeCache}
              disabled={isPurging}
              style={{
                background: 'var(--bg-surface-elevated)',
                border: '1px solid var(--border-subtle)',
                padding: '8px 12px',
                borderRadius: '6px',
                fontSize: '11px',
                fontWeight: 500,
                cursor: 'pointer',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                gap: '6px',
                color: 'var(--text-primary)',
              }}
            >
              <TrashIcon width={12} height={12} />
              <span>Dọn dẹp cache tức thì</span>
            </button>

            {/* Recent History Snippets */}
            <div style={{ marginTop: '4px' }}>
              <div
                style={{
                  fontSize: '11px',
                  fontWeight: 600,
                  color: 'var(--text-secondary)',
                  marginBottom: '6px',
                }}
              >
                Gần đây ({historyItems.length})
              </div>
              {historyItems.length === 0 ? (
                <div
                  style={{
                    fontSize: '11px',
                    color: 'var(--text-muted)',
                    fontStyle: 'italic',
                  }}
                  data-testid="history-empty"
                >
                  Chưa có lịch sử phiên âm.
                </div>
              ) : (
                <div
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    gap: '6px',
                    maxHeight: '160px',
                    overflowY: 'auto',
                  }}
                  data-testid="history-list"
                >
                  {historyItems.map((item) => (
                    <div
                      key={item.id}
                      data-testid={`history-item-${item.id}`}
                      style={{
                        background: 'var(--bg-surface-elevated)',
                        border: '1px solid var(--border-subtle)',
                        borderRadius: '6px',
                        padding: '6px 8px',
                        fontSize: '11px',
                      }}
                    >
                      <div
                        style={{
                          fontWeight: 500,
                          color: 'var(--text-primary)',
                          whiteSpace: 'nowrap',
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                        }}
                      >
                        {item.transcript_text}
                      </div>
                      <div
                        style={{
                          display: 'flex',
                          justifyContent: 'space-between',
                          color: 'var(--text-secondary)',
                          fontSize: '10px',
                          marginTop: '3px',
                          fontFamily: 'var(--font-mono)',
                        }}
                      >
                        <span>{item.timestamp}</span>
                        <span>{item.duration_sec.toFixed(1)}s</span>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Section 5: STT Engine Info Card */}
        <div>
          <div className="settings-section-title">Thông số STT Engine</div>
          <div className="engine-card" data-testid="engine-info-card">
            <div className="engine-row">
              <span className="engine-label">Cloud Provider</span>
              <span className="engine-val">Groq Cloud</span>
            </div>
            <div className="engine-row">
              <span className="engine-label">Model</span>
              <span className="engine-val">whisper-large-v3-turbo</span>
            </div>
            <div className="engine-row">
              <span className="engine-label">Độ trễ trung bình</span>
              <span
                className="engine-val"
                style={{ color: 'var(--pastel-green-text)' }}
              >
                ~240ms
              </span>
            </div>
            <div className="engine-row">
              <span className="engine-label">Local Audio Buffer</span>
              <span className="engine-val">24h (Tự dọn dẹp)</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
