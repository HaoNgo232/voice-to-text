import React from 'react';

export const Waveform: React.FC = () => {
  return (
    <div className="pill-waveform" aria-label="Sóng âm thanh ghi âm">
      <div className="wave-bar" style={{ animationDelay: '0.1s' }} />
      <div className="wave-bar" style={{ animationDelay: '0.3s' }} />
      <div className="wave-bar" style={{ animationDelay: '0.5s' }} />
      <div className="wave-bar" style={{ animationDelay: '0.2s' }} />
      <div className="wave-bar" style={{ animationDelay: '0.4s' }} />
      <div className="wave-bar" style={{ animationDelay: '0.15s' }} />
    </div>
  );
};
