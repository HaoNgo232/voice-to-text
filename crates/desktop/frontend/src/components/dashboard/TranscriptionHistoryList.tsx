import React, { useState, useRef } from 'react';
import {
  ClockIcon,
  PlayIcon,
  PauseIcon,
  CopyIcon,
  TrashIcon,
  CheckIcon,
  MagicWandIcon,
} from '../icons';
import { safeInvoke } from '../../utils/ipc';
import type { HistoryItemDto } from '../../types';

interface TranscriptionHistoryListProps {
  items: HistoryItemDto[];
  onItemDeleted?: () => void;
}

export const TranscriptionHistoryList: React.FC<TranscriptionHistoryListProps> = ({
  items,
  onItemDeleted,
}) => {
  const [playingId, setPlayingId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [targetInputValue, setTargetInputValue] = useState(
    'Xin chào ban giám đốc, tôi gửi báo cáo tiến độ...'
  );
  const audioPlayerRef = useRef<HTMLAudioElement | null>(null);

  const handlePlayAudio = async (id: string) => {
    // If currently playing the same id, stop it
    if (playingId === id && audioPlayerRef.current) {
      audioPlayerRef.current.pause();
      audioPlayerRef.current = null;
      setPlayingId(null);
      return;
    }

    // Stop any active audio
    if (audioPlayerRef.current) {
      audioPlayerRef.current.pause();
      audioPlayerRef.current = null;
      setPlayingId(null);
    }

    try {
      const base64Data = await safeInvoke<string>('get_audio_data', { id });
      if (!base64Data) {
        alert('Audio Buffer không khả dụng hoặc đã hết hạn theo Retention Policy (24 giờ).');
        return;
      }

      const audio = new Audio(base64Data);
      audioPlayerRef.current = audio;
      setPlayingId(id);

      audio.onended = () => {
        setPlayingId(null);
        audioPlayerRef.current = null;
      };

      audio.onerror = () => {
        setPlayingId(null);
        audioPlayerRef.current = null;
        alert('Không thể phát Audio Buffer này.');
      };

      await audio.play();
    } catch (err) {
      setPlayingId(null);
      audioPlayerRef.current = null;
      alert(`Lỗi khi nạp Audio Buffer: ${String(err)}`);
    }
  };

  const handleCopy = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      setTimeout(() => setCopiedId(null), 2000);
    } catch (err) {
      console.error('Không thể sao chép văn bản:', err);
    }
  };

  const handleDelete = async (id: string) => {
    if (!window.confirm('Bạn có chắc chắn muốn xóa Dictation Session này khỏi lịch sử?')) {
      return;
    }

    try {
      await safeInvoke('delete_history_item', { id });
      if (playingId === id && audioPlayerRef.current) {
        audioPlayerRef.current.pause();
        audioPlayerRef.current = null;
        setPlayingId(null);
      }
      onItemDeleted?.();
    } catch (err) {
      alert(`Lỗi khi xóa Dictation Session: ${String(err)}`);
    }
  };

  const formatDuration = (sec: number): string => {
    const totalSec = Math.max(0, Math.round(sec));
    const mins = Math.floor(totalSec / 60);
    const secs = totalSec % 60;
    return `${mins}:${String(secs).padStart(2, '0')}`;
  };

  const formatTimestamp = (item: HistoryItemDto): string => {
    if (item.timestamp_formatted) return item.timestamp_formatted;
    if (!item.timestamp) return '';
    try {
      const d = new Date(item.timestamp_epoch_ms || item.timestamp);
      if (!isNaN(d.getTime())) {
        const year = d.getFullYear();
        const month = String(d.getMonth() + 1).padStart(2, '0');
        const day = String(d.getDate()).padStart(2, '0');
        const hours = String(d.getHours()).padStart(2, '0');
        const mins = String(d.getMinutes()).padStart(2, '0');
        return `${hours}:${mins} · ${day}/${month}/${year}`;
      }
    } catch {}
    return item.timestamp.split('.')[0].replace('T', ' ');
  };

  return (
    <section className="window-card history-panel flex flex-col h-auto lg:h-full lg:self-stretch min-h-0" id="historySection">
      <div className="window-header flex items-center justify-between px-5 py-3.5 bg-[var(--bg-surface-elevated)] border-b border-[var(--border-subtle)] min-h-[46px]">
        <div className="window-title flex items-center gap-2 text-[13px] font-semibold tracking-tight text-[var(--text-primary)]">
          <ClockIcon width={14} height={14} className="text-[var(--text-secondary)]" />
          <span>Lịch sử phiên âm (Transcription History)</span>
        </div>

        <div className="history-header-actions">
          <div className="history-count font-mono text-[11px] text-[var(--text-secondary)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] px-2.5 py-0.5 rounded-full">
            {items.length} phiên đã lưu
          </div>
        </div>
      </div>

      {/* Target App Banner & Test Input Field */}
      <div className="target-app-banner bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-lg p-3.5 mx-4 sm:mx-5 mt-4 flex items-center justify-between flex-wrap gap-2">
        <div>
          <div className="target-title text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <rect x="2" y="4" width="20" height="16" rx="2"></rect>
              <path d="M7 15h10M7 9h4"></path>
            </svg>
            <span>Trường nhập liệu mẫu (Target Input Field)</span>
          </div>
          <div className="target-desc text-[11px] text-[var(--text-secondary)] mt-0.5">
            Văn bản phiên âm được tự động dán thông qua cơ chế Clipboard Paste Injection.
          </div>
        </div>
        <span className="tag tag-blue font-mono text-[10px]">Active Focus</span>
      </div>

      <div className="px-4 sm:px-5 mt-2.5 mb-2">
        <textarea
          id="targetSimInput"
          rows={2}
          className="target-input-sim w-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] focus:border-[var(--text-primary)] rounded-md px-3.5 py-2.5 text-[13px] text-[var(--text-primary)] font-sans transition-all outline-none resize-none"
          value={targetInputValue}
          onChange={(e) => setTargetInputValue(e.target.value)}
          placeholder="Bấm phím tắt hoặc nút Recording để chèn giọng nói vào đây..."
        />
      </div>

      <div className="history-list flex-1 min-h-0 px-4 sm:px-5 pb-5 overflow-y-auto" id="historyList">
        {items.length === 0 ? (
          <div className="history-empty-state py-12 text-center text-[var(--text-secondary)] text-[13px] flex flex-col items-center gap-2">
            <MagicWandIcon width={24} height={24} className="text-[var(--text-muted)]" />
            <p>Chưa có Dictation Session nào được ghi nhận.</p>
            <p className="text-xs text-[var(--text-muted)]">
              Nhấn tổ hợp phím tắt của bạn và bắt đầu nói để tạo Dictation Session đầu tiên.
            </p>
          </div>
        ) : (
          items.map((item) => {
            const isPlaying = playingId === item.id;
            const isCopied = copiedId === item.id;
            const sizeKb = item.audio_size_bytes
              ? Math.round(item.audio_size_bytes / 1024)
              : null;

            return (
              <article className="history-item" key={item.id}>
                <div className="history-top flex items-center justify-between flex-wrap gap-2">
                  <div className="history-time flex items-center gap-1.5 font-mono text-[11px] text-[var(--text-secondary)]">
                    <ClockIcon width={12} height={12} />
                    <span>{formatTimestamp(item)}</span>
                  </div>

                  <div className="history-meta-tags flex items-center gap-1.5 flex-wrap">
                    <span className="tag tag-green">{item.duration_sec.toFixed(1)}s</span>
                    {sizeKb !== null && (
                      <span className="tag tag-yellow">{sizeKb} KB</span>
                    )}
                    <span className="tag tag-blue">Groq Turbo</span>
                  </div>
                </div>

                <p className="history-text">"{item.transcript_text}"</p>

                <div className="history-actions">
                  {item.has_audio ? (
                    <div className={`audio-player-mini ${isPlaying ? 'audio-playing' : ''}`}>
                      <button
                        type="button"
                        className="btn-play"
                        title={isPlaying ? 'Dừng phát' : 'Nghe lại Audio Buffer'}
                        onClick={() => handlePlayAudio(item.id)}
                      >
                        {isPlaying ? (
                          <PauseIcon width={10} height={10} />
                        ) : (
                          <PlayIcon width={10} height={10} />
                        )}
                      </button>

                      <div className="mini-waveform">
                        <div className="wave-bar-mini" />
                        <div className="wave-bar-mini" />
                        <div className="wave-bar-mini" />
                        <div className="wave-bar-mini" />
                        <div className="wave-bar-mini" />
                      </div>

                      <span
                        style={{
                          fontSize: '11px',
                          color: 'var(--text-secondary)',
                          fontFamily: 'var(--font-mono)',
                        }}
                      >
                        {formatDuration(item.duration_sec)}
                      </span>
                    </div>
                  ) : (
                    <span style={{ fontSize: '11px', color: 'var(--text-muted)' }}>
                      (Audio Buffer đã hết hạn theo Retention Policy)
                    </span>
                  )}

                  <div style={{ display: 'flex', gap: '6px' }}>
                    <button
                      type="button"
                      className="btn-tool"
                      onClick={() => handleCopy(item.id, item.transcript_text)}
                      title="Sao chép văn bản"
                    >
                      {isCopied ? (
                        <>
                          <CheckIcon width={12} height={12} color="var(--pastel-green-text)" />
                          <span style={{ color: 'var(--pastel-green-text)' }}>Đã chép!</span>
                        </>
                      ) : (
                        <>
                          <CopyIcon width={12} height={12} />
                          <span>Sao chép</span>
                        </>
                      )}
                    </button>

                    <button
                      type="button"
                      className="btn-tool danger"
                      onClick={() => handleDelete(item.id)}
                      title="Xóa Dictation Session khỏi lịch sử"
                    >
                      <TrashIcon width={12} height={12} />
                    </button>
                  </div>
                </div>
              </article>
            );
          })
        )}
      </div>
    </section>
  );
};
