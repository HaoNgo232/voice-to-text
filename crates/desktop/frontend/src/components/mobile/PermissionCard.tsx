import React from 'react';

export interface PermissionCardProps {
  id: string;
  title: string;
  description: string;
  intentAction: string;
  isGranted: boolean;
  icon?: React.ReactNode;
  onToggle?: (granted: boolean) => void;
  onOpenSettings?: (intent: string) => void;
  testId?: string;
}

export const PermissionCard: React.FC<PermissionCardProps> = ({
  id,
  title,
  description,
  intentAction,
  isGranted,
  icon,
  onToggle,
  onOpenSettings,
  testId = `perm-card-${id}`,
}) => {
  return (
    <div
      className={`permission-card ${isGranted ? 'granted' : 'denied'}`}
      data-testid={testId}
    >
      <div className="perm-info">
        <div className="perm-name">
          {icon}
          <span>{title}</span>
        </div>
        <div className="perm-desc">{description}</div>
        <button
          type="button"
          className="perm-intent-link"
          data-testid={`${testId}-intent`}
          onClick={() => onOpenSettings?.(intentAction)}
          title={`Mở cài đặt: ${intentAction}`}
        >
          <svg
            width="10"
            height="10"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
            <polyline points="15 3 21 3 21 9" />
            <line x1="10" y1="14" x2="21" y2="3" />
          </svg>
          <span>{intentAction}</span>
        </button>
      </div>

      <div className="perm-actions">
        <span
          className={`perm-badge ${isGranted ? 'granted' : 'denied'}`}
          data-testid={`${testId}-badge`}
        >
          {isGranted ? 'Đã cấp' : 'Chưa cấp'}
        </span>
        <label className="toggle-switch" title={isGranted ? 'Thu hồi quyền' : 'Cấp quyền'}>
          <input
            type="checkbox"
            id={`toggle-${id}`}
            checked={isGranted}
            onChange={(e) => onToggle?.(e.target.checked)}
            data-testid={`${testId}-toggle`}
            aria-label={`Bật/tắt quyền ${title}`}
          />
          <span className="slider" />
        </label>
      </div>
    </div>
  );
};
