import React, { useState } from 'react';
import { DatabaseIcon, TrashIcon, UpdateIcon, CheckIcon } from '../icons';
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
  const fileCount = stats ? stats.file_count : 0;

  return (
    <div className="settings-card">
      <div className="settings-card-header">
        <div className="card-title">
          <DatabaseIcon width={14} height={14} />
          <span>Bộ nhớ đệm âm thanh (Audio Buffer Cache)</span>
        </div>

        <span className="tag tag-blue">
          <span>{mb} MB</span>
        </span>
      </div>

      <p className="card-desc">
        Tất cả Audio Buffer được lưu tạm thời ({fileCount} files) để hỗ trợ tính năng Thử lại khi mất mạng và tự động dọn dẹp theo Retention Policy (24 giờ).
      </p>

      <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <button
          type="button"
          className="btn-secondary"
          onClick={handlePurge}
          disabled={isPurging}
        >
          {isPurging ? (
            <UpdateIcon width={12} height={12} className="spinner-icon" />
          ) : (
            <TrashIcon width={12} height={12} />
          )}
          <span>{isPurging ? 'Đang dọn dẹp...' : 'Dọn dẹp bộ nhớ đệm (Purge Cache)'}</span>
        </button>

        {purgeResult && (
          <span
            style={{
              fontSize: '11px',
              display: 'inline-flex',
              alignItems: 'center',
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
    </div>
  );
};
