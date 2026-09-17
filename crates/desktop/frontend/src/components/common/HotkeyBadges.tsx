import React from 'react';

export interface HotkeyBadgesProps {
  hotkey: string;
  className?: string;
  separatorStyle?: React.CSSProperties;
}

export const HotkeyBadges: React.FC<HotkeyBadgesProps> = ({
  hotkey,
  className,
  separatorStyle,
}) => {
  const parts = hotkey.split('+').map((p) => p.trim()).filter(Boolean);

  return (
    <span className={className}>
      {parts.map((part, index) => {
        const name =
          part.length <= 4
            ? part.toUpperCase()
            : part.charAt(0).toUpperCase() + part.slice(1).toLowerCase();
        return (
          <React.Fragment key={`${part}-${index}`}>
            {index > 0 && (
              <span style={separatorStyle || { color: 'var(--text-secondary)', fontSize: '11px', margin: '0 2px' }}>
                +
              </span>
            )}
            <kbd>{name}</kbd>
          </React.Fragment>
        );
      })}
    </span>
  );
};
