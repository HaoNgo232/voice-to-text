import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import { HotkeyBadges } from '../components/common/HotkeyBadges';
import { DictationPill } from '../components/indicator/DictationPill';
import { FloatingDictationBar } from '../components/indicator/FloatingDictationBar';
import { IndicatorApp } from '../components/indicator/IndicatorApp';
import { RetryToast } from '../components/indicator/RetryToast';
import { ApiKeySettingsCard } from '../components/dashboard/ApiKeySettingsCard';
import { TranscriptionHistoryList } from '../components/dashboard/TranscriptionHistoryList';
import * as ipcModule from '../utils/ipc';
import type { ErrorPayload, HistoryItemDto } from '../types';

vi.mock('../utils/ipc', () => ({
  safeInvoke: vi.fn(),
  safeListen: vi.fn().mockResolvedValue(() => {}),
  startWindowDrag: vi.fn(),
}));

describe('Frontend Components Unit Tests', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  describe('HotkeyBadges', () => {
    it('renders keys separated by + signs with uppercase text', () => {
      const { container } = render(<HotkeyBadges hotkey="ctrl+shift+space" />);
      const kbds = container.querySelectorAll('kbd');
      expect(kbds.length).toBe(3);
      expect(kbds[0].textContent).toBe('CTRL');
      expect(kbds[1].textContent).toBe('Shift');
      expect(kbds[2].textContent).toBe('Space');
    });
  });

  describe('DictationPill Semantic States & Styles', () => {
    it('renders state-idle when idle', () => {
      const { container } = render(
        <DictationPill state="Idle" secondsElapsed={0} hotkey="ctrl+space" />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-idle');
      expect(screen.getByText('Sẵn sàng')).toBeInTheDocument();
    });

    it('renders state-sessionactive with timer and waveform when session is active', () => {
      const { container } = render(
        <DictationPill state="SessionActive" secondsElapsed={65} />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-sessionactive');
      expect(screen.getByText('Đang nghe...')).toBeInTheDocument();
      expect(screen.getByText('01:05')).toBeInTheDocument();
      expect(container.querySelector('.pill-waveform')).toBeInTheDocument();
    });

    it('renders state-transcribing when transcribing', () => {
      const { container } = render(
        <DictationPill state="Transcribing" secondsElapsed={0} />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-transcribing');
      expect(screen.getByText('Groq Whisper...')).toBeInTheDocument();
      expect(screen.getByText('Đang giải mã âm thanh')).toBeInTheDocument();
    });

    it('renders state-success with latency', () => {
      const { container } = render(
        <DictationPill state="Success" secondsElapsed={0} latencyMs={280} />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-success');
      expect(screen.getByText('Đã chèn văn bản!')).toBeInTheDocument();
      expect(screen.getByText('độ trễ 280ms')).toBeInTheDocument();
    });

    it('renders state-success with transcript snippet and latency', () => {
      const { container } = render(
        <DictationPill
          state="Success"
          secondsElapsed={0}
          latencyMs={240}
          transcriptSnippet="Xin chào Việt Nam..."
        />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-success');
      expect(screen.getByText('Đã chèn văn bản!')).toBeInTheDocument();
      expect(screen.getByText('Xin chào Việt Nam... • 240ms')).toBeInTheDocument();
    });

    it('renders state-error class (NOT state-idle) on Error state', () => {
      const { container } = render(
        <DictationPill state="Error" secondsElapsed={0} hotkey="ctrl+space" />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-error');
      expect(pill).not.toHaveClass('state-idle');
      expect(screen.getByText('Lỗi phiên âm')).toBeInTheDocument();
    });

    it('renders [Lỗi nén âm thanh] title on Error state when errorMessage indicates audio encoding error', () => {
      const { container } = render(
        <DictationPill
          state="Error"
          secondsElapsed={0}
          hotkey="ctrl+space"
          errorMessage="Audio encoding error: Opus encoding failed: Invalid frame rate"
        />
      );
      const pill = container.querySelector('.dictation-pill');
      expect(pill).toHaveClass('state-error');
      expect(screen.getByText('Lỗi nén âm thanh')).toBeInTheDocument();
    });

    it('triggers onStop and onCancel callbacks when buttons are clicked', () => {
      const onStopMock = vi.fn();
      const onCancelMock = vi.fn();
      render(
        <DictationPill
          state="SessionActive"
          secondsElapsed={5}
          onStop={onStopMock}
          onCancel={onCancelMock}
        />
      );

      const stopBtn = screen.getByLabelText('Dừng và chèn văn bản');
      const cancelBtn = screen.getByLabelText('Tắt / Hủy phiên âm');
      expect(stopBtn).toBeInTheDocument();
      expect(cancelBtn).toBeInTheDocument();

      fireEvent.click(stopBtn);
      expect(onStopMock).toHaveBeenCalledTimes(1);

      fireEvent.click(cancelBtn);
      expect(onCancelMock).toHaveBeenCalledTimes(1);
    });

    it('starts a window drag on pill mousedown and ignores clicks on the action buttons', () => {
      const onDragStart = vi.fn();
      const { container } = render(
        <DictationPill
          state="SessionActive"
          secondsElapsed={3}
          onDragStart={onDragStart}
          onCancel={vi.fn()}
        />
      );

      const pill = container.querySelector('.dictation-pill') as HTMLElement;
      expect(pill).toHaveClass('pill-draggable');

      fireEvent.mouseDown(pill);
      expect(onDragStart).toHaveBeenCalledTimes(1);

      fireEvent.mouseDown(screen.getByLabelText('Tắt / Hủy phiên âm'));
      expect(onDragStart).toHaveBeenCalledTimes(1);
    });

    it('renders an indeterminate progress bar only while transcribing', () => {
      const transcribing = render(<DictationPill state="Transcribing" secondsElapsed={0} />);
      expect(transcribing.container.querySelector('.pill-progress')).toBeInTheDocument();
      transcribing.unmount();

      const idle = render(<DictationPill state="Idle" secondsElapsed={0} />);
      expect(idle.container.querySelector('.pill-progress')).not.toBeInTheDocument();
    });
  });

  describe('RetryToast with ErrorPayload Data Clump refactoring', () => {
    const mockError: ErrorPayload = {
      error_message: 'Mất kết nối tới máy chủ Groq Whisper',
      buffer_duration_sec: 4.8,
      partial_transcript: 'Xin chào các bạn',
    };

    it('renders error message and buffer duration correctly', () => {
      render(
        <RetryToast
          error={mockError}
          onRetry={vi.fn()}
          onClose={vi.fn()}
        />
      );

      expect(screen.getByText(/Mất kết nối tới máy chủ Groq Whisper/)).toBeInTheDocument();
      expect(screen.getByText(/Audio Buffer \(4.8s\)/)).toBeInTheDocument();
    });

    it('triggers onRetry when retry button is clicked', () => {
      const onRetry = vi.fn();
      render(
        <RetryToast
          error={mockError}
          onRetry={onRetry}
          onClose={vi.fn()}
        />
      );

      fireEvent.click(screen.getByText('Thử lại (Retry)'));
      expect(onRetry).toHaveBeenCalledTimes(1);
    });

    it('copies error log to clipboard on copy click', async () => {
      const writeSpy = vi.spyOn(navigator.clipboard, 'writeText');
      render(
        <RetryToast
          error={mockError}
          onRetry={vi.fn()}
          onClose={vi.fn()}
        />
      );

      await waitFor(() => {
        fireEvent.click(screen.getByText('Sao chép log'));
      });
      expect(writeSpy).toHaveBeenCalledWith(
        expect.stringContaining('Mất kết nối tới máy chủ Groq Whisper')
      );
    });

    it('triggers onClose when close icon is clicked', () => {
      const onClose = vi.fn();
      render(
        <RetryToast
          error={mockError}
          onRetry={vi.fn()}
          onClose={onClose}
        />
      );

      fireEvent.click(screen.getByLabelText('Đóng thông báo'));
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });

  describe('TranscriptionHistoryList deletion (no confirmation popup)', () => {
    const mockItem: HistoryItemDto = {
      id: 'session-1',
      timestamp: '2026-09-17T16:11:00',
      timestamp_epoch_ms: Date.now(),
      duration_sec: 1.0,
      transcript_text: 'Tiếng Việt hoàn chỉnh: Phở bò, bún chả, cà phê trứng và bánh mì Sài Gòn.',
      has_audio: false,
      audio_size_bytes: null,
    };

    it('deletes the Dictation Session immediately without asking for confirmation', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue(undefined);
      const confirmSpy = vi.spyOn(window, 'confirm');
      const onItemDeleted = vi.fn();

      render(<TranscriptionHistoryList items={[mockItem]} onItemDeleted={onItemDeleted} />);

      fireEvent.click(screen.getByTitle('Xóa Dictation Session khỏi lịch sử'));

      await waitFor(() => {
        expect(ipcModule.safeInvoke).toHaveBeenCalledWith('delete_history_item', {
          id: 'session-1',
        });
      });
      expect(confirmSpy).not.toHaveBeenCalled();
      expect(onItemDeleted).toHaveBeenCalledTimes(1);

      confirmSpy.mockRestore();
    });
  });

  describe('ApiKeySettingsCard View vs Edit mode toggle', () => {
    it('starts in View Mode displaying masked key and Chỉnh sửa button', () => {
      render(<ApiKeySettingsCard initialKey="gsk_1234567890abcdef" />);

      // Should be masked
      expect(screen.getByText(/gsk_.*cdef/)).toBeInTheDocument();
      expect(screen.getByText('Chỉnh sửa')).toBeInTheDocument();
      // Should not show raw input in View mode
      expect(screen.queryByPlaceholderText('gsk_...')).not.toBeInTheDocument();
    });

    it('toggles between masked and full API key without overflowing its field', () => {
      const longKey = 'gsk_p2g9lkn7jq8GCfmB0m7YWgdyb3FYKLVU80TEsecVx9';
      render(<ApiKeySettingsCard initialKey={longKey} />);

      const masked = screen.getByText(/gsk_•+cVx9/);
      expect(masked).toHaveClass('key-display');

      // Reveal: the raw key renders on the truncating element and carries a title tooltip
      fireEvent.click(screen.getByTitle('Hiện khóa API'));
      const revealed = screen.getByText(longKey);
      expect(revealed).toHaveClass('key-display');
      expect(revealed).toHaveAttribute('title', longKey);

      // Hide again
      fireEvent.click(screen.getByTitle('Ẩn khóa API'));
      expect(screen.getByText(/gsk_•+cVx9/)).toBeInTheDocument();
    });

    it('switches to Edit Mode when clicking Chỉnh sửa and reverts on Hủy', () => {
      render(<ApiKeySettingsCard initialKey="gsk_1234567890abcdef" />);

      // Switch to Edit Mode
      fireEvent.click(screen.getByText('Chỉnh sửa'));
      const input = screen.getByPlaceholderText('gsk_...') as HTMLInputElement;
      expect(input).toBeInTheDocument();
      expect(input.value).toBe('gsk_1234567890abcdef');
      expect(screen.getByText('Lưu khóa')).toBeInTheDocument();
      expect(screen.getByText('Hủy')).toBeInTheDocument();

      // Modify and click Cancel
      fireEvent.change(input, { target: { value: 'gsk_modified' } });
      fireEvent.click(screen.getByText('Hủy'));

      // Back to View Mode with original key preserved
      expect(screen.queryByPlaceholderText('gsk_...')).not.toBeInTheDocument();
      expect(screen.getByText('Chỉnh sửa')).toBeInTheDocument();
    });

    it('saves updated key and returns to View Mode', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue(undefined);
      const onKeySaved = vi.fn();

      render(
        <ApiKeySettingsCard initialKey="gsk_initial12345678" onKeySaved={onKeySaved} />
      );

      fireEvent.click(screen.getByText('Chỉnh sửa'));
      const input = screen.getByPlaceholderText('gsk_...');
      fireEvent.change(input, { target: { value: 'gsk_updated99999999' } });

      fireEvent.click(screen.getByText('Lưu khóa'));

      await waitFor(() => {
        expect(ipcModule.safeInvoke).toHaveBeenCalledWith('save_api_key', {
          apiKey: 'gsk_updated99999999',
        });
      });

      expect(onKeySaved).toHaveBeenCalledWith('gsk_updated99999999');

      // Returns to View mode with updated key
      await waitFor(() => {
        expect(screen.getByText('Chỉnh sửa')).toBeInTheDocument();
      });
    });
  });

  describe('Android FloatingDictationBar Overlay States', () => {
    it('renders idle state with "Chạm để nói" and "Groq Turbo" badge, only mic button triggers dictation', () => {
      const onMicTap = vi.fn();
      render(<FloatingDictationBar state="idle" onMicTap={onMicTap} />);

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-idle');
      expect(screen.getByText('Chạm để nói')).toBeInTheDocument();
      expect(screen.getByText('Groq Turbo')).toBeInTheDocument();

      // Clicking full bar should NOT trigger dictation
      fireEvent.click(bar);
      expect(onMicTap).not.toHaveBeenCalled();

      // Clicking mic button DOES trigger dictation
      fireEvent.click(screen.getByTestId('f-bar-mic'));
      expect(onMicTap).toHaveBeenCalledTimes(1);
    });

    it('supports press-and-hold (Push-to-Talk) on microphone button', () => {
      const onMicTap = vi.fn();
      const onStop = vi.fn();
      let currentTime = 1000;
      const nowSpy = vi.spyOn(Date, 'now').mockImplementation(() => currentTime);

      render(
        <FloatingDictationBar
          state="idle"
          onMicTap={onMicTap}
          onStop={onStop}
        />
      );

      const micBtn = screen.getByTestId('f-bar-mic');

      // Pointer down immediately begins dictation session
      fireEvent.pointerDown(micBtn, { button: 0 });
      expect(onMicTap).toHaveBeenCalledTimes(1);

      // Held for 500ms (>= 350ms Push-to-Talk threshold)
      currentTime += 500;
      fireEvent.pointerUp(micBtn);
      expect(onStop).toHaveBeenCalledTimes(1);

      nowSpy.mockRestore();
    });

    it('supports quick tap-to-toggle without premature stop', () => {
      const onMicTap = vi.fn();
      const onStop = vi.fn();
      let currentTime = 1000;
      const nowSpy = vi.spyOn(Date, 'now').mockImplementation(() => currentTime);

      render(
        <FloatingDictationBar
          state="idle"
          onMicTap={onMicTap}
          onStop={onStop}
        />
      );

      const micBtn = screen.getByTestId('f-bar-mic');

      // Pointer down begins dictation
      fireEvent.pointerDown(micBtn, { button: 0 });
      expect(onMicTap).toHaveBeenCalledTimes(1);

      // Quick tap release after 120ms (< 350ms threshold) keeps recording active
      currentTime += 120;
      fireEvent.pointerUp(micBtn);
      expect(onStop).not.toHaveBeenCalled();

      nowSpy.mockRestore();
    });

    it('allows microphone button to start a new dictation session in retry state', () => {
      const onMicTap = vi.fn();
      render(<FloatingDictationBar state="retry" onMicTap={onMicTap} />);

      const micBtn = screen.getByTestId('f-bar-mic');
      fireEvent.click(micBtn);
      expect(onMicTap).toHaveBeenCalledTimes(1);
    });

    it('renders recording state with waveform, timer, and Huỷ/Xong buttons', () => {
      const onStop = vi.fn();
      const onCancel = vi.fn();

      render(
        <FloatingDictationBar
          state="recording"
          secondsElapsed={8}
          onStop={onStop}
          onCancel={onCancel}
        />
      );

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-recording');
      expect(screen.getByTestId('f-bar-waves')).toBeInTheDocument();
      expect(screen.getByText('00:08')).toBeInTheDocument();

      const cancelBtn = screen.getByTestId('btn-bar-cancel');
      const stopBtn = screen.getByTestId('btn-bar-stop');

      fireEvent.click(cancelBtn);
      expect(onCancel).toHaveBeenCalledTimes(1);

      fireEvent.click(stopBtn);
      expect(onStop).toHaveBeenCalledTimes(1);
    });

    it('renders transcribing state with "Đang xử lý Groq..." and spinner', () => {
      render(<FloatingDictationBar state="transcribing" />);

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-transcribing');
      expect(screen.getByText('Đang xử lý Groq...')).toBeInTheDocument();
      expect(screen.getByTestId('f-bar-spinner')).toBeInTheDocument();
    });

    it('renders injected state with "✓ Đã chèn văn bản!" and latency', () => {
      render(<FloatingDictationBar state="injected" latencyMs={185} />);

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-injected');
      expect(screen.getByText('✓ Đã chèn văn bản!')).toBeInTheDocument();
      expect(screen.getByText('185ms')).toBeInTheDocument();
    });

    it('renders retry state with error description and [Thử lại] button', () => {
      const onRetry = vi.fn();
      render(
        <FloatingDictationBar
          state="retry"
          errorMessage="Mất kết nối mạng"
          onRetry={onRetry}
        />
      );

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-retry');
      expect(screen.getByText('Lỗi mạng (Audio đã lưu)')).toBeInTheDocument();

      const retryBtn = screen.getByTestId('btn-bar-retry');
      expect(retryBtn).toHaveTextContent('Thử lại');

      fireEvent.click(retryBtn);
      expect(onRetry).toHaveBeenCalledTimes(1);
    });

    it('renders retry state with [Lỗi nén âm thanh] when audio encoding fails', () => {
      const onRetry = vi.fn();
      render(
        <FloatingDictationBar
          state="retry"
          errorMessage="Audio encoding error: Opus encoding failed: Invalid packet structure"
          onRetry={onRetry}
        />
      );

      const bar = screen.getByTestId('floating-dictation-bar');
      expect(bar).toHaveClass('state-retry');
      expect(screen.getByText('Lỗi nén âm thanh')).toBeInTheDocument();
      expect(screen.getByTestId('f-bar-status')).toHaveAttribute(
        'title',
        'Lỗi nén âm thanh: Không thể nén Opus (Invalid packet structure)'
      );

      const retryBtn = screen.getByTestId('btn-bar-retry');
      expect(retryBtn).toHaveTextContent('Thử lại');
      fireEvent.click(retryBtn);
      expect(onRetry).toHaveBeenCalledTimes(1);
    });
  });

  describe('RetryToast Component Localization & Error Reporting', () => {
    it('renders [Lỗi nén âm thanh] title and compression message when audio encoding fails', () => {
      const onRetry = vi.fn();
      const onClose = vi.fn();
      render(
        <RetryToast
          error={{
            error_message: 'Audio encoding error: Opus encoding failed: Invalid frame rate',
            buffer_duration_sec: 2.5,
          }}
          onRetry={onRetry}
          onClose={onClose}
        />
      );

      const titleElements = screen.getAllByText('Lỗi nén âm thanh');
      expect(titleElements.length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText(/Quá trình nén âm thanh bị lỗi/)).toBeInTheDocument();
      expect(screen.getByText(/2.5s/)).toBeInTheDocument();
    });
  });

  describe('IndicatorApp Floating Overlay State Machine & Snippet Feedback', () => {
    beforeEach(() => {
      vi.clearAllMocks();
    });

    it('renders initial Idle state with ready text and hotkey', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue('ctrl+space');
      await act(async () => {
        render(<IndicatorApp />);
      });

      expect(screen.getByText('Sẵn sàng')).toBeInTheDocument();
      expect(screen.getByText('CTRL')).toBeInTheDocument();
      expect(screen.getByText('Space')).toBeInTheDocument();
    });

    it('transitions through SessionActive -> Transcribing -> Success with snippet', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue('ctrl+space');
      render(<IndicatorApp />);

      // 1. SessionActive event
      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'SessionActive',
        });
      });

      expect(screen.getByText('Đang nghe...')).toBeInTheDocument();
      expect(screen.getByText('00:00')).toBeInTheDocument();

      // 2. Transcribing event
      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'Transcribing',
        });
      });

      expect(screen.getByText('Groq Whisper...')).toBeInTheDocument();
      expect(screen.getByText('Đang giải mã âm thanh')).toBeInTheDocument();

      // 3. Success event with latency and transcript snippet
      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'Success',
          payload: {
            latency_ms: 180,
            transcript_snippet: 'Xin chào thế giới!',
          },
        });
      });

      expect(screen.getByText('Đã chèn văn bản!')).toBeInTheDocument();
      expect(screen.getByText('Xin chào thế giới! • 180ms')).toBeInTheDocument();
    });

    it('shows RetryToast on Error event and invokes retry_last_dictation on Retry click', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue(undefined);
      render(<IndicatorApp />);

      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'Error',
          payload: {
            error_message: 'Mất kết nối máy chủ STT',
            buffer_duration_sec: 3.5,
          },
        });
      });

      expect(screen.getByRole('alert')).toBeInTheDocument();
      expect(screen.getByText(/Mất kết nối máy chủ STT/)).toBeInTheDocument();
      expect(screen.getByText(/3.5s/)).toBeInTheDocument();

      const retryBtn = screen.getByText('Thử lại (Retry)');
      fireEvent.click(retryBtn);

      expect(ipcModule.safeInvoke).toHaveBeenCalledWith('retry_last_dictation');
    });

    it('propagates audio encoding error message to DictationPill and RetryToast with [Lỗi nén âm thanh] title', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue(undefined);
      render(<IndicatorApp />);

      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'Error',
          payload: {
            error_message: 'Speech recognition error: Audio encoding error: Opus encoding failed: corrupted buffer',
            buffer_duration_sec: 3.5,
          },
        });
      });

      expect(screen.getByRole('alert')).toBeInTheDocument();
      // Both DictationPill and RetryToast render 'Lỗi nén âm thanh'
      const titles = screen.getAllByText('Lỗi nén âm thanh');
      expect(titles.length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText(/Quá trình nén âm thanh bị lỗi/)).toBeInTheDocument();
      expect(screen.getByText(/3.5s/)).toBeInTheDocument();
    });

    it('invokes stop_dictation when stop button is clicked in SessionActive state', async () => {
      vi.mocked(ipcModule.safeInvoke).mockResolvedValue('Văn bản');
      render(<IndicatorApp />);

      act(() => {
        (window as unknown as { setIndicatorState: (p: unknown) => void }).setIndicatorState({
          state: 'SessionActive',
        });
      });

      const stopBtn = screen.getByLabelText('Dừng và chèn văn bản');
      fireEvent.click(stopBtn);

      expect(ipcModule.safeInvoke).toHaveBeenCalledWith('stop_dictation');
    });
  });
});
