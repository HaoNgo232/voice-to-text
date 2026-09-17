import React from 'react';
import { MicIcon } from '../icons';

interface HeaderProps {
  statusText?: string;
  isOnline?: boolean;
}

export const Header: React.FC<HeaderProps> = ({
  statusText = 'Hệ thống sẵn sàng',
  isOnline = true,
}) => {
  return (
    <header className="desktop-system-bar">
      <div className="sys-brand">
        <MicIcon width={16} height={16} />
        <span>Voice-to-Text Desktop</span>
      </div>

      <div className="sys-info">
        <div className={`status-badge ${isOnline ? '' : 'warning'}`}>
          <span className="status-badge-dot" />
          <span>{statusText}</span>
        </div>
      </div>
    </header>
  );
};
