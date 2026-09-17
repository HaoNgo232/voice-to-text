import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { PermissionCard } from '../components/mobile/PermissionCard';
import { MobileSettingsView } from '../components/mobile/MobileSettingsView';
import * as ipcModule from '../utils/ipc';
import type {
  AndroidPermissionsState,
  AndroidSettingsDto,
  HistoryItemDto,
  CacheStatsDto,
} from '../types';

vi.mock('../utils/ipc', () => ({
  safeInvoke: vi.fn(),
  safeListen: vi.fn().mockResolvedValue(() => {}),
  startWindowDrag: vi.fn(),
}));

describe('Android Mobile Permissions & Settings Component Tests', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(ipcModule.safeInvoke).mockImplementation(
      async (cmd: string, args?: Record<string, unknown>) => {
        switch (cmd) {
          case 'test_groq_connection':
            return {
              success: true,
              message: 'Kết nối Groq STT Cloud thành công.',
            } as any;
          case 'open_android_permission_settings':
            return {
              success: true,
              intent: (args?.intent as string) || 'android.settings.SETTINGS',
            } as any;
          case 'save_android_settings':
            return true as any;
          case 'purge_android_cache':
            return {
              files_removed: 5,
              bytes_reclaimed: 2500000,
              megabytes_reclaimed: 2.5,
            } as any;
          case 'get_cache_stats':
            return {
              file_count: 5,
              bytes: 2500000,
              megabytes: 2.5,
            } as any;
          case 'get_transcription_history':
            return [] as any;
          case 'get_android_settings':
            return null as any;
          default:
            return null as any;
        }
      }
    );
  });

  describe('PermissionCard', () => {
    it('renders permission details, intent link, and status badge correctly', () => {
      const onToggle = vi.fn();
      const onOpenSettings = vi.fn();

      render(
        <PermissionCard
          id="test-perm"
          title="Accessibility Service"
          description="Tự động nhận diện bàn phím và chèn văn bản vào trường nhập liệu."
          intentAction="android.settings.ACCESSIBILITY_SETTINGS"
          isGranted={false}
          onToggle={onToggle}
          onOpenSettings={onOpenSettings}
        />
      );

      expect(screen.getByText('Accessibility Service')).toBeInTheDocument();
      expect(
        screen.getByText(
          'Tự động nhận diện bàn phím và chèn văn bản vào trường nhập liệu.'
        )
      ).toBeInTheDocument();
      expect(
        screen.getByText('android.settings.ACCESSIBILITY_SETTINGS')
      ).toBeInTheDocument();

      const badge = screen.getByTestId('perm-card-test-perm-badge');
      expect(badge).toHaveTextContent('Chưa cấp');
      expect(badge).toHaveClass('denied');

      // Click intent link
      const intentBtn = screen.getByTestId('perm-card-test-perm-intent');
      fireEvent.click(intentBtn);
      expect(onOpenSettings).toHaveBeenCalledWith(
        'android.settings.ACCESSIBILITY_SETTINGS'
      );

      // Toggle switch
      const toggle = screen.getByTestId('perm-card-test-perm-toggle');
      expect(toggle).not.toBeChecked();
      fireEvent.click(toggle);
      expect(onToggle).toHaveBeenCalledWith(true);
    });

    it('renders granted state with appropriate badge styling', () => {
      render(
        <PermissionCard
          id="overlay-perm"
          title="Hiển thị trên ứng dụng khác"
          description="Cho phép Floating Bar bám phía trên bàn phím ảo."
          intentAction="android.settings.action.MANAGE_OVERLAY_PERMISSION"
          isGranted={true}
        />
      );

      const badge = screen.getByTestId('perm-card-overlay-perm-badge');
      expect(badge).toHaveTextContent('Đã cấp');
      expect(badge).toHaveClass('granted');

      const toggle = screen.getByTestId('perm-card-overlay-perm-toggle');
      expect(toggle).toBeChecked();
    });
  });

  describe('MobileSettingsView', () => {
    const mockPermissions: AndroidPermissionsState = {
      accessibility: 'granted',
      overlay: 'granted',
      record_audio: 'granted',
    };

    const mockSettings: AndroidSettingsDto = {
      groq_api_key: 'gsk_test_api_key_12345',
      activation_mode: 'auto_hybrid',
      permissions: mockPermissions,
      engine_info: {
        provider: 'Groq Cloud',
        model: 'whisper-large-v3-turbo',
        average_latency_ms: 240,
        buffer_retention_hours: 24,
      },
    };

    const mockHistory: HistoryItemDto[] = [
      {
        id: 'mob-1',
        timestamp: '14:30',
        timestamp_epoch_ms: Date.now() - 60000,
        duration_sec: 3.5,
        transcript_text: 'Thử nghiệm nhập liệu bằng giọng nói trên mobile.',
        has_audio: true,
      },
    ];

    const mockCacheStats: CacheStatsDto = {
      file_count: 5,
      bytes: 2500000,
      megabytes: 2.5,
    };

    it('renders step-by-step onboarding cards and completed banner when all permissions and key are present', () => {
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialPermissions={mockPermissions}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      expect(screen.getByText('Cài đặt Voice-to-Text')).toBeInTheDocument();
      expect(screen.getByText('Quyền hệ thống (Bắt buộc)')).toBeInTheDocument();
      expect(screen.getByText('Accessibility Service')).toBeInTheDocument();
      expect(screen.getByText('Hiển thị trên ứng dụng khác')).toBeInTheDocument();
      expect(screen.getByText('Quyền Microphone')).toBeInTheDocument();

      const statusPill = screen.getByTestId('onboarding-status-pill');
      expect(statusPill).toHaveTextContent('✓ Hoàn tất');
      expect(statusPill).toHaveClass('ready');
    });

    it('displays incomplete onboarding status when permissions are missing', () => {
      const incompletePerms: AndroidPermissionsState = {
        accessibility: 'denied',
        overlay: 'granted',
        record_audio: 'granted',
      };

      render(
        <MobileSettingsView
          initialPermissions={incompletePerms}
          initialSettings={{ ...mockSettings, permissions: incompletePerms }}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const statusPill = screen.getByTestId('onboarding-status-pill');
      expect(statusPill).toHaveTextContent('Chưa hoàn tất');
      expect(statusPill).toHaveClass('incomplete');
    });

    it('toggles permission switch and notifies onPermissionsChange callback', () => {
      const onPermissionsChange = vi.fn();
      render(
        <MobileSettingsView
          initialPermissions={mockPermissions}
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
          onPermissionsChange={onPermissionsChange}
        />
      );

      const micToggle = screen.getByTestId('perm-card-record-audio-toggle');
      expect(micToggle).toBeChecked();

      fireEvent.click(micToggle);

      expect(onPermissionsChange).toHaveBeenCalledWith(
        expect.objectContaining({
          record_audio: 'denied',
        })
      );
    });

    it('dispatches system intent IPC when clicking intent link', async () => {
      render(
        <MobileSettingsView
          initialPermissions={mockPermissions}
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const intentBtn = screen.getByTestId('perm-card-accessibility-intent');
      fireEvent.click(intentBtn);

      await waitFor(() => {
        expect(ipcModule.safeInvoke).toHaveBeenCalledWith(
          'open_android_permission_settings',
          { intent: 'android.settings.ACCESSIBILITY_SETTINGS' }
        );
      });
    });

    it('toggles Groq API Key password visibility', () => {
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const input = screen.getByTestId('input-api-key');
      expect(input).toHaveAttribute('type', 'password');

      const toggleBtn = screen.getByTestId('btn-toggle-key-visibility');
      fireEvent.click(toggleBtn);
      expect(input).toHaveAttribute('type', 'text');

      fireEvent.click(toggleBtn);
      expect(input).toHaveAttribute('type', 'password');
    });

    it('tests Groq connection successfully and displays success result', async () => {
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const testBtn = screen.getByTestId('btn-test-connection');
      fireEvent.click(testBtn);

      await waitFor(() => {
        const resultBanner = screen.getByTestId('test-result-banner');
        expect(resultBanner).toHaveTextContent('Kết nối Groq STT Cloud thành công.');
      });
    });

    it('saves settings and emits onSettingsSave callback', async () => {
      const onSettingsSave = vi.fn();

      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
          onSettingsSave={onSettingsSave}
        />
      );

      const saveBtn = screen.getByTestId('btn-save-settings');
      fireEvent.click(saveBtn);

      await waitFor(() => {
        expect(ipcModule.safeInvoke).toHaveBeenCalledWith(
          'save_android_settings',
          expect.objectContaining({
            settings: expect.objectContaining({
              groq_api_key: 'gsk_test_api_key_12345',
            }),
          })
        );
        expect(onSettingsSave).toHaveBeenCalled();
        expect(screen.getByTestId('save-message-banner')).toHaveTextContent(
          'Đã lưu cấu hình thành công!'
        );
      });
    });

    it('switches activation mode preference buttons', () => {
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const pttBtn = screen.getByTestId('mode-btn-push-to-talk');
      fireEvent.click(pttBtn);
      expect(pttBtn).toHaveClass('active');
      expect(
        screen.getByText('Nhấn giữ nút mic để thu âm, thả tay để kết thúc và chèn văn bản.')
      ).toBeInTheDocument();

      const toggleBtn = screen.getByTestId('mode-btn-toggle');
      fireEvent.click(toggleBtn);
      expect(toggleBtn).toHaveClass('active');
      expect(
        screen.getByText('Chạm một lần để bắt đầu nói, chạm lại để hoàn tất phiên âm.')
      ).toBeInTheDocument();
    });

    it('cleans up audio cache and updates stats', async () => {
      render(
        <MobileSettingsView
          initialCacheStats={mockCacheStats}
          initialHistory={mockHistory}
        />
      );

      const purgeBtn = screen.getByTestId('btn-purge-cache');
      fireEvent.click(purgeBtn);

      await waitFor(() => {
        expect(ipcModule.safeInvoke).toHaveBeenCalledWith('purge_android_cache');
        expect(screen.getByTestId('purge-message-banner')).toHaveTextContent(
          'Đã dọn dẹp ~2.5 MB bộ nhớ đệm audio.'
        );
        expect(screen.getByTestId('cache-size-badge')).toHaveTextContent('0 tệp (~0.0 MB)');
      });
    });

    it('renders STT engine specifications card', () => {
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
        />
      );

      const engineCard = screen.getByTestId('engine-info-card');
      expect(engineCard).toBeInTheDocument();
      expect(screen.getByText('Groq Cloud')).toBeInTheDocument();
      expect(screen.getByText('whisper-large-v3-turbo')).toBeInTheDocument();
      expect(screen.getByText('~240ms')).toBeInTheDocument();
      expect(screen.getByText('24h (Tự dọn dẹp)')).toBeInTheDocument();
    });

    it('calls onBack callback when clicking header back button', () => {
      const onBack = vi.fn();
      render(
        <MobileSettingsView
          initialSettings={mockSettings}
          initialHistory={mockHistory}
          initialCacheStats={mockCacheStats}
          onBack={onBack}
        />
      );

      const backBtn = screen.getByTestId('btn-settings-back');
      fireEvent.click(backBtn);
      expect(onBack).toHaveBeenCalledTimes(1);
    });
  });
});
