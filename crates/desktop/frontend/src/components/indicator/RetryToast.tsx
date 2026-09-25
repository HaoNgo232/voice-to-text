import React, { useState } from 'react';
import {
  ExclamationTriangleIcon,
  Cross2Icon,
  ReloadIcon,
  CopyIcon,
  CheckIcon,
} from '../icons';
import type { ErrorPayload } from '../../types';

interface RetryToastProps {
  error: ErrorPayload;
  onRetry: () => void;
  onClose: () => void;
}

export const RetryToast: React.FC<RetryToastProps> = ({
  error,
  onRetry,
  onClose,
}) => {
  const {
    error_message: errorMessage,
    buffer_duration_sec: bufferDurationSec,
    partial_transcript: partialTranscript,
  } = error;
  const [copied, setCopied] = useState(false);

  const isEncodingError = Boolean(
    errorMessage &&
      (errorMessage.includes('Audio encoding error') || errorMessage.includes('Opus'))
  );

  const handleCopyLog = async () => {
    let copyContent = '';
    if (errorMessage && partialTranscript) {
      copyContent = `Lỗi: ${errorMessage}\nVăn bản một phần: ${partialTranscript}`;
    } else if (errorMessage) {
      copyContent = errorMessage;
    } else if (partialTranscript) {
      copyContent = partialTranscript;
    } else {
      copyContent = isEncodingError ? 'Lỗi nén âm thanh Audio Buffer' : 'Lỗi phiên âm Audio Buffer';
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
          <ExclamationTriangleIcon width={12} height={12} />
          <span>{isEncodingError ? 'Lỗi nén âm thanh' : 'Lỗi phiên âm'}</span>
        </div>
        <button
          type="button"
          className="toast-close"
          onClick={onClose}
          title="Đóng thông báo"
          aria-label="Đóng thông báo"
        >
          <Cross2Icon width={14} height={14} />
        </button>
      </div>

      <div className="toast-title">
        {isEncodingError ? 'Lỗi nén âm thanh' : 'Không thể gửi yêu cầu phiên âm'}
      </div>
      
      <p className="toast-body">
        {errorMessage ? (
          <>
            {isEncodingError
              ? `Quá trình nén âm thanh bị lỗi: ${errorMessage}`
              : `Quá trình phiên âm bị gián đoạn: ${errorMessage}`}
            <br />
          </>
        ) : null}
        <strong>Audio Buffer{bufferText}</strong> đã được giữ an toàn trong cache. Bạn không cần nói lại.
      </p>

      <div className="toast-actions">
        <button type="button" className="btn-retry" onClick={onRetry}>
          <ReloadIcon width={12} height={12} />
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
              <CheckIcon width={12} height={12} color="var(--pastel-green-text)" />
              <span style={{ color: 'var(--pastel-green-text)' }}>Đã sao chép!</span>
            </>
          ) : (
            <>
              <CopyIcon width={12} height={12} />
              <span>Sao chép log</span>
            </>
          )}
        </button>
      </div>
    </div>
  );
};
