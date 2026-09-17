import React, { useState } from 'react';
import {
  EyeOpenIcon,
  EyeNoneIcon,
  CheckIcon,
  ExclamationTriangleIcon,
  UpdateIcon,
  Pencil1Icon,
  Cross2Icon,
} from '../icons';
import { safeInvoke } from '../../utils/ipc';
import type { ConnectionTestResult } from '../../types';

interface ApiKeySettingsCardProps {
  initialKey: string;
  onKeySaved?: (key: string) => void;
}

export const ApiKeySettingsCard: React.FC<ApiKeySettingsCardProps> = ({
  initialKey,
  onKeySaved,
}) => {
  const [apiKey, setApiKey] = useState(initialKey);
  const [editValue, setEditValue] = useState(initialKey);
  const [isEditing, setIsEditing] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [isTesting, setIsTesting] = useState(false);
  const [saveStatus, setSaveStatus] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(null);

  // Sync initial key when loaded
  React.useEffect(() => {
    setApiKey(initialKey);
    setEditValue(initialKey);
  }, [initialKey]);

  const maskKey = (key: string): string => {
    const trimmed = key.trim();
    if (!trimmed) return 'Chưa cấu hình API Key';
    if (trimmed.length <= 8) return '•'.repeat(8);
    const prefix = trimmed.slice(0, 4);
    const suffix = trimmed.slice(-4);
    return `${prefix}${'•'.repeat(14)}${suffix}`;
  };

  const handleSave = async () => {
    const trimmed = editValue.trim();
    setIsSaving(true);
    setSaveStatus('Đang lưu...');
    try {
      await safeInvoke('save_api_key', { apiKey: trimmed });
      setApiKey(trimmed);
      setIsEditing(false);
      setSaveStatus('Đã lưu cấu hình');
      onKeySaved?.(trimmed);
      setTimeout(() => setSaveStatus(null), 2500);
      // Auto test after save
      await handleTest(trimmed);
    } catch (err) {
      setSaveStatus(`Lỗi: ${String(err)}`);
    } finally {
      setIsSaving(false);
    }
  };

  const handleCancel = () => {
    setEditValue(apiKey);
    setIsEditing(false);
    setSaveStatus(null);
  };

  const handleTest = async (candidateKey?: string) => {
    const keyToTest = candidateKey !== undefined ? candidateKey : (isEditing ? editValue.trim() : apiKey.trim());
    setIsTesting(true);
    try {
      const res = await safeInvoke<ConnectionTestResult>('test_groq_connection', {
        candidateKey: keyToTest || null,
      });
      setTestResult(res);
    } catch (err) {
      setTestResult({
        success: false,
        message: `Lỗi kiểm tra: ${String(err)}`,
      });
    } finally {
      setIsTesting(false);
    }
  };

  return (
    <div className="form-group flex flex-col gap-1.5">
      <div className="form-label text-xs uppercase font-medium text-[var(--text-secondary)] flex justify-between items-center">
        <span>GROQ CLOUD API KEY</span>
        {testResult ? (
          <span className={`tag ${testResult.success ? 'tag-green' : 'tag-red'}`}>
            {testResult.success ? (
              <CheckIcon width={10} height={10} />
            ) : (
              <ExclamationTriangleIcon width={10} height={10} />
            )}
            <span>{testResult.success ? 'ĐÃ KẾT NỐI' : 'LỖI KẾT NỐI'}</span>
          </span>
        ) : (
          <span className={`tag ${apiKey ? 'tag-green' : 'tag-yellow'}`}>
            {apiKey ? 'ĐÃ KẾT NỐI' : 'CHƯA CẤU HÌNH'}
          </span>
        )}
      </div>

      {!isEditing ? (
        /* View Mode */
        <div>
          <div className="input-wrapper">
            <div
              className="text-input flex items-center justify-between cursor-pointer"
              onClick={() => setShowPassword(!showPassword)}
            >
              <span className="font-mono text-xs">{showPassword ? apiKey : maskKey(apiKey)}</span>
              <button
                type="button"
                className="input-btn-right"
                onClick={(e) => {
                  e.stopPropagation();
                  setShowPassword(!showPassword);
                }}
                title={showPassword ? 'Ẩn khóa API' : 'Hiện khóa API'}
              >
                {showPassword ? (
                  <EyeNoneIcon width={14} height={14} />
                ) : (
                  <EyeOpenIcon width={14} height={14} />
                )}
              </button>
            </div>
          </div>

          <div className="flex gap-2 items-center flex-wrap mt-2">
            <button
              type="button"
              className="btn-secondary"
              onClick={() => {
                setEditValue(apiKey);
                setIsEditing(true);
                setSaveStatus(null);
              }}
            >
              <Pencil1Icon width={12} height={12} />
              <span>Chỉnh sửa</span>
            </button>

            {apiKey && (
              <button
                type="button"
                className="btn-secondary"
                onClick={() => handleTest()}
                disabled={isTesting}
              >
                {isTesting ? (
                  <UpdateIcon width={12} height={12} className="spinner-icon" />
                ) : null}
                <span>{isTesting ? 'Đang kiểm tra...' : 'Kiểm tra kết nối'}</span>
              </button>
            )}
          </div>
        </div>
      ) : (
        /* Edit Mode */
        <div className="flex flex-col gap-2">
          <div className="input-wrapper">
            <input
              type={showPassword ? 'text' : 'password'}
              className="text-input"
              placeholder="gsk_..."
              value={editValue}
              onChange={(e) => setEditValue(e.target.value)}
              spellCheck={false}
              autoComplete="off"
              autoFocus
            />
            <button
              type="button"
              className="input-btn-right"
              onClick={() => setShowPassword(!showPassword)}
              title={showPassword ? 'Ẩn khóa API' : 'Hiện khóa API'}
            >
              {showPassword ? (
                <EyeNoneIcon width={14} height={14} />
              ) : (
                <EyeOpenIcon width={14} height={14} />
              )}
            </button>
          </div>

          <div className="flex gap-2 items-center flex-wrap">
            <button
              type="button"
              className="btn-primary"
              onClick={handleSave}
              disabled={isSaving}
            >
              {isSaving ? (
                <UpdateIcon width={12} height={12} className="spinner-icon" />
              ) : (
                <CheckIcon width={12} height={12} />
              )}
              <span>{isSaving ? 'Đang lưu...' : 'Lưu khóa'}</span>
            </button>

            <button
              type="button"
              className="btn-secondary"
              onClick={handleCancel}
              disabled={isSaving}
            >
              <Cross2Icon width={12} height={12} />
              <span>Hủy</span>
            </button>

            <button
              type="button"
              className="btn-secondary"
              onClick={() => handleTest(editValue.trim())}
              disabled={isTesting}
            >
              {isTesting ? (
                <UpdateIcon width={12} height={12} className="spinner-icon" />
              ) : null}
              <span>{isTesting ? 'Đang kiểm tra...' : 'Kiểm tra kết nối'}</span>
            </button>

            {saveStatus && (
              <span
                style={{
                  fontSize: '11px',
                  color: saveStatus.startsWith('Lỗi')
                    ? 'var(--pastel-red-text)'
                    : 'var(--pastel-green-text)',
                }}
              >
                {saveStatus}
              </span>
            )}
          </div>
        </div>
      )}

      <span className="form-hint text-[11px] text-[var(--text-secondary)] mt-1 block">
        Mô hình STT: <code>whisper-large-v3-turbo</code> (Độ trễ trung bình ~240ms)
      </span>
    </div>
  );
};
