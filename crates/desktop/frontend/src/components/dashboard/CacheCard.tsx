import React, { useState } from 'react';
import { TrashIcon, UpdateIcon, CheckIcon } from '../icons';
import { safeInvoke } from '../../utils/ipc';
import type { CacheStatsDto, PurgeStatsDto } from '../../types';

interface CacheCardProps {
  stats: CacheStatsDto | null;
  onPurgeSuccess?: () => void;
}

export const CacheCard: React.FC<CacheCardProps> = ({ stats, onPurgeSuccess }) => {
  const [isPurging, setIsPurging] = useState(false);
  const [purgeResult, setPurgeResult] = useState<string | null>(null);

  const handlePurge = async () => {
    setIsPurging(true);
    setPurgeResult(null);
    try {
      const res = await safeInvoke<PurgeStatsDto>('purge_cache');
      setPurgeResult(`Đã giải phóng ${res.megabytes_reclaimed.toFixed(1)} MB (${res.files_removed} files)`);
      onPurgeSuccess?.();
      setTimeout(() => setPurgeResult(null), 3000);
    } catch (err) {
      setPurgeResult(`Lỗi dọn dẹp: ${String(err)}`);
    } finally {
      setIsPurging(false);
    }
  };

  const mb = stats ? stats.megabytes.toFixed(1) : '0.0';

  return (
    <div className="cache-card bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-lg p-4 flex flex-col gap-3">
      <div className="cache-meta flex justify-between items-center">
        <span className="cache-title text-xs font-semibold text-[var(--text-primary)]">
          Audio Buffer Cache (24h)
        </span>
        <span className="cache-size font-mono text-[11px] font-medium text-[var(--pastel-blue-text)] bg-[var(--pastel-blue-bg)] border border-[var(--pastel-blue-border)] px-2 py-0.5 rounded-full">
          {mb} MB
        </span>
      </div>

      <p className="cache-desc text-xs text-[var(--text-secondary)] leading-relaxed">
        Audio buffer được giữ an toàn trong 24 giờ để hỗ trợ thử lại tức thì khi mất mạng. Văn bản phiên âm được lưu vĩnh viễn.
      </p>

      <button
        type="button"
        className="btn-purge w-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:bg-[var(--bg-surface-hover)] hover:border-[#d5d5d3] text-[var(--text-primary)] text-xs font-medium py-2 px-3 rounded-md cursor-pointer flex items-center justify-center gap-2 transition-all active:scale-[0.98] disabled:opacity-60"
        onClick={handlePurge}
        disabled={isPurging}
      >
        {isPurging ? (
          <UpdateIcon width={13} height={13} className="spinner-icon" />
        ) : (
          <TrashIcon width={13} height={13} />
        )}
        <span>{isPurging ? 'Đang dọn dẹp...' : 'Dọn dẹp cache tức thì'}</span>
      </button>

      {purgeResult && (
        <span
          style={{
            fontSize: '11px',
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            gap: '4px',
            color: purgeResult.startsWith('Lỗi')
              ? 'var(--pastel-red-text)'
              : 'var(--pastel-green-text)',
          }}
        >
          {!purgeResult.startsWith('Lỗi') && <CheckIcon width={12} height={12} />}
          {purgeResult}
        </span>
      )}
    </div>
  );
};
