import React from 'react';

export {
  MixerHorizontalIcon,
  EyeOpenIcon,
  EyeNoneIcon,
  CheckIcon,
  ExclamationTriangleIcon,
  UpdateIcon,
  TrashIcon,
  CounterClockwiseClockIcon,
  ClockIcon,
  PlayIcon,
  PauseIcon,
  CopyIcon,
  MagicWandIcon,
  KeyboardIcon,
  Pencil1Icon,
  Cross2Icon,
  ReloadIcon,
  GearIcon,
} from '@radix-ui/react-icons';

// Clean SVG primitive for Microphone
export const MicIcon: React.FC<React.SVGProps<SVGSVGElement>> = ({
  width = 15,
  height = 15,
  ...props
}) => (
  <svg
    width={width}
    height={height}
    viewBox="0 0 16 16"
    fill="currentColor"
    xmlns="http://www.w3.org/2000/svg"
    {...props}
  >
    <path d="M8 1a2.5 2.5 0 0 0-2.5 2.5v5a2.5 2.5 0 0 0 5 0v-5A2.5 2.5 0 0 0 8 1Zm1.5 7.5a1.5 1.5 0 0 1-3 0v-5a1.5 1.5 0 0 1 3 0v5Z" />
    <path d="M3.5 7a.5.5 0 0 1 .5.5 4 4 0 0 0 8 0 .5.5 0 0 1 1 0 5 5 0 0 1-4.5 4.975V14h2a.5.5 0 0 1 0 1h-5a.5.5 0 0 1 0-1h2v-1.525A5 5 0 0 1 3.5 7.5a.5.5 0 0 1 .5-.5Z" />
  </svg>
);

// Clean SVG primitive for Database
export const DatabaseIcon: React.FC<React.SVGProps<SVGSVGElement>> = ({
  width = 15,
  height = 15,
  ...props
}) => (
  <svg
    width={width}
    height={height}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.2"
    strokeLinecap="round"
    strokeLinejoin="round"
    xmlns="http://www.w3.org/2000/svg"
    {...props}
  >
    <ellipse cx="8" cy="4" rx="6" ry="2.5" />
    <path d="M2 4v4c0 1.38 2.69 2.5 6 2.5s6-1.12 6-2.5V4" />
    <path d="M2 8v4c0 1.38 2.69 2.5 6 2.5s6-1.12 6-2.5V8" />
  </svg>
);

// Clean SVG primitive for Key
export const KeyIcon: React.FC<React.SVGProps<SVGSVGElement>> = ({
  width = 15,
  height = 15,
  ...props
}) => (
  <svg
    width={width}
    height={height}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.2"
    strokeLinecap="round"
    strokeLinejoin="round"
    xmlns="http://www.w3.org/2000/svg"
    {...props}
  >
    <circle cx="5.5" cy="6.5" r="3.5" />
    <path d="M8 9l5.5 5.5" />
    <path d="M11 12l2-1" />
    <path d="M12.5 13.5l2-1" />
  </svg>
);

// Clean SVG primitive for Stop Action
export const StopIcon: React.FC<React.SVGProps<SVGSVGElement>> = ({
  width = 14,
  height = 14,
  ...props
}) => (
  <svg
    width={width}
    height={height}
    viewBox="0 0 16 16"
    fill="currentColor"
    xmlns="http://www.w3.org/2000/svg"
    {...props}
  >
    <rect x="3.5" y="3.5" width="9" height="9" rx="1.5" />
  </svg>
);
