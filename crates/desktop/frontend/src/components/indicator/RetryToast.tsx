import React, { useState } from 'react';
import { AlertCircle, X, RotateCcw, Copy, Check } from 'lucide-react';

interface RetryToastProps {
  errorMessage: string;
  bufferDurationSec?: number;
  partialTranscript?: string;
  onRetry: () => void;
  onClose: () => void;
}

export const RetryToast: React.FC<RetryToastProps> = ({
  errorMessage,
  bufferDurationSec,
  partialTranscript,
  onRetry,
  onClose,
}) => {
  const [copied, setCopied] = useState(false);

  const handleCopyLog = async () => {
    let copyContent = '';
    if (errorMessage && partialTranscript) {
      copyContent = `Lỗi: ${errorMessage}\nVăn bản một phần: ${partialTranscript}`;
    } else if (errorMessage) {
      copyContent = errorMessage;
    } else if (partialTranscript) {
      copyContent = partialTranscript;
    } else {
      copyContent = 'Lỗi phiên âm Audio Buffer';
    }

    try {
      await navigator.clipboard.writeText(copyContent);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (err) {
      console.error('Không thể sao chép log vào clipboard:', err);
    }
  };

  const bufferText = bufferDurationSec && bufferDurationSec > 0
    ? ` (${bufferDurationSec.toFixed(1)}s)`
    : '';

  return (
    <div className="retry-toast show" role="alert">
      <div className="toast-header">
        <div className="toast-tag">
          <AlertCircle size={12} strokeWidth={2.5} />
          <span>Lỗi phiên âm</span>
        </div>
        <button
          type="button"
          className="toast-close"
          onClick={onClose}
          title="Đóng thông báo"
          aria-label="Đóng thông báo"
        >
          <X size={14} />
        </button>
      </div>

      <div className="toast-title">Không thể gửi yêu cầu phiên âm</div>
      
      <p className="toast-body">
        {errorMessage ? (
          <>
            Quá trình phiên âm bị gián đoạn: {errorMessage}
            <br />
          </>
        ) : null}
        <strong>Audio buffer{bufferText}</strong> đã được giữ an toàn trong cache. Bạn không cần nói lại.
      </p>

      <div className="toast-actions">
        <button type="button" className="btn-retry" onClick={onRetry}>
          <RotateCcw size={12} strokeWidth={2.5} />
          <span>Thử lại (Retry)</span>
        </button>
        <button
          type="button"
          className="btn-toast-secondary"
          onClick={handleCopyLog}
          title="Sao chép chi tiết lỗi vào bộ nhớ tạm"
        >
          {copied ? (
            <>
              <Check size={12} color="var(--pastel-green-text)" />
              <span style={{ color: 'var(--pastel-green-text)' }}>Đã sao chép!</span>
            </>
          ) : (
            <>
              <Copy size={12} />
              <span>Sao chép log</span>
            </>
          )}
        </button>
      </div>
    </div>
  );
};
