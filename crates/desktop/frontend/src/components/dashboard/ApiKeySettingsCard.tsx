import React, { useState } from 'react';
import { Key, Eye, EyeOff, Check, AlertCircle, Loader2 } from 'lucide-react';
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
  const [showPassword, setShowPassword] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [isTesting, setIsTesting] = useState(false);
  const [saveStatus, setSaveStatus] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(null);

  // Sync initial key when loaded
  React.useEffect(() => {
    setApiKey(initialKey);
  }, [initialKey]);

  const handleSave = async () => {
    const trimmed = apiKey.trim();
    setIsSaving(true);
    setSaveStatus('Đang lưu...');
    try {
      await safeInvoke('save_api_key', { apiKey: trimmed });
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

  const handleTest = async (candidateKey?: string) => {
    const keyToTest = candidateKey !== undefined ? candidateKey : apiKey.trim();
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
    <div className="settings-card">
      <div className="settings-card-header">
        <div className="card-title">
          <Key size={14} />
          <span>Groq Cloud API Key</span>
        </div>

        {testResult && (
          <span className={`tag ${testResult.success ? 'tag-green' : 'tag-red'}`}>
            {testResult.success ? <Check size={10} /> : <AlertCircle size={10} />}
            <span>{testResult.success ? 'Đã kết nối' : testResult.message}</span>
          </span>
        )}
      </div>

      <p className="card-desc">
        Sử dụng Groq Whisper-large-v3 để nhận diện giọng nói siêu tốc. Khóa API được mã hóa an toàn trên máy cục bộ.
      </p>

      <div className="input-wrapper">
        <input
          type={showPassword ? 'text' : 'password'}
          className="text-input"
          placeholder="gsk_..."
          value={apiKey}
          onChange={(e) => setApiKey(e.target.value)}
          spellCheck={false}
          autoComplete="off"
        />
        <button
          type="button"
          className="input-icon-btn"
          onClick={() => setShowPassword(!showPassword)}
          title={showPassword ? 'Ẩn khóa API' : 'Hiện khóa API'}
        >
          {showPassword ? <EyeOff size={14} /> : <Eye size={14} />}
        </button>
      </div>

      <div style={{ display: 'flex', gap: '8px', alignItems: 'center', marginTop: '2px' }}>
        <button
          type="button"
          className="btn-primary"
          onClick={handleSave}
          disabled={isSaving}
        >
          {isSaving ? <Loader2 size={12} className="spinner-icon" /> : null}
          <span>{isSaving ? 'Đang lưu...' : 'Lưu khóa'}</span>
        </button>

        <button
          type="button"
          className="btn-secondary"
          onClick={() => handleTest()}
          disabled={isTesting}
        >
          {isTesting ? <Loader2 size={12} className="spinner-icon" /> : null}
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
  );
};
