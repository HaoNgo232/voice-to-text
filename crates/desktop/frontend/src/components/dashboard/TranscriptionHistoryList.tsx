import React, { useState, useRef } from 'react';
import {
  CounterClockwiseClockIcon,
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

  return (
    <section className="window-card history-panel" id="historySection">
      <div className="window-header">
        <div className="window-title">
          <CounterClockwiseClockIcon width={14} height={14} />
          <span>Lịch sử nhận diện giọng nói</span>
        </div>

        <div className="history-header-actions">
          <span className="tag">
            <span>{items.length} Dictation Session{items.length === 1 ? '' : 's'}</span>
          </span>
        </div>
      </div>

      <div className="history-list" id="historyList">
        {items.length === 0 ? (
          <div className="history-empty-state">
            <MagicWandIcon width={24} height={24} color="var(--text-muted)" />
            <p>Chưa có Dictation Session nào được ghi nhận.</p>
            <p style={{ fontSize: '12px', color: 'var(--text-muted)' }}>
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
                <div className="history-top">
                  <div className="history-time">
                    <ClockIcon width={12} height={12} />
                    <span>{item.timestamp_formatted || item.timestamp}</span>
                  </div>

                  <div className="history-meta-tags">
                    <span className="tag tag-green">{item.duration_sec.toFixed(1)}s</span>
                    {sizeKb !== null && (
                      <span className="tag tag-yellow">{sizeKb} KB</span>
                    )}
                    <span className="tag tag-blue">Groq Whisper</span>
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
