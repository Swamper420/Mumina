import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function base(size: number, props: IconProps) {
  const { size: _s, ...rest } = props;
  return {
    width: size,
    height: size,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.5,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true as const,
    ...rest,
  };
}

/** Crisp geometric Mumina brand emblem (soundwave inside obsidian-blue Aero shield) */
export function BrandIcon(props: IconProps) {
  const size = props.size ?? 16;
  const { size: _s, ...rest } = props;
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true" {...rest}>
      <defs>
        <linearGradient id="mumina-emblem-bg" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#4c8bc4" />
          <stop offset="48%" stopColor="#2c5d8c" />
          <stop offset="52%" stopColor="#1d4469" />
          <stop offset="100%" stopColor="#2a5a87" />
        </linearGradient>
      </defs>
      <rect
        x="1"
        y="1"
        width="14"
        height="14"
        rx="3"
        fill="url(#mumina-emblem-bg)"
        stroke="#7bc0fa"
        strokeWidth="1"
      />
      <path
        d="M3.8 11.2V4.8L8 9.2L12.2 4.8V11.2"
        stroke="#f2f8ff"
        strokeWidth="1.7"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function MinimizeIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)} viewBox="0 0 12 12">
      <path d="M2 8.5H10" strokeWidth="1.5" />
    </svg>
  );
}

export function MaximizeIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)} viewBox="0 0 12 12">
      <rect x="2" y="2.2" width="8" height="7.6" rx="0.6" strokeWidth="1.4" />
      <path d="M2 3.8H10" strokeWidth="1.4" />
    </svg>
  );
}

export function RestoreIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)} viewBox="0 0 12 12">
      <path d="M4.2 3.8V2.2H9.8V7.8H8.2" strokeWidth="1.3" />
      <rect x="2.2" y="4.2" width="5.8" height="5.6" rx="0.5" strokeWidth="1.3" />
    </svg>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)} viewBox="0 0 12 12">
      <path d="M2.6 2.6L9.4 9.4M9.4 2.6L2.6 9.4" strokeWidth="1.6" />
    </svg>
  );
}

export function ConnectIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M6 2.5V5.5M10 2.5V5.5M4.5 5.5H11.5V7.8C11.5 9.7 9.9 11.2 8 11.2C6.1 11.2 4.5 9.7 4.5 7.8V5.5ZM8 11.2V13.8" />
    </svg>
  );
}

export function DisconnectIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M6.5 3.5H4C3.2 3.5 2.5 4.2 2.5 5V11C2.5 11.8 3.2 12.5 4 12.5H6.5M10.5 5.2L13.5 8L10.5 10.8M6.5 8H13.2" />
    </svg>
  );
}

export function SettingsIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 2.2V3.6M8 12.4V13.8M2.2 8H3.6M12.4 8H13.8M3.9 3.9L4.9 4.9M11.1 11.1L12.1 12.1M12.1 3.9L11.1 4.9M4.9 11.1L3.9 12.1" />
    </svg>
  );
}

export function TelemetryIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M1.8 8.5H4.2L5.8 4L8.2 12L10.2 6.8L11.6 8.5H14.2" />
    </svg>
  );
}

export function ChannelVoiceIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M2.5 6.2H5L8.2 3.4V12.6L5 9.8H2.5V6.2Z" />
      <path d="M10.8 5.6C11.7 6.3 12.2 7.1 12.2 8C12.2 8.9 11.7 9.7 10.8 10.4" />
    </svg>
  );
}

export function MicIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <rect x="5.8" y="2.2" width="4.4" height="7" rx="2.2" />
      <path d="M3.6 7.8C3.6 10.2 5.6 11.8 8 11.8C10.4 11.8 12.4 10.2 12.4 7.8M8 11.8V14M5.6 14H10.4" />
    </svg>
  );
}

export function MicOffIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M5.8 5.2V4.4C5.8 3.2 6.8 2.2 8 2.2C9.2 2.2 10.2 3.2 10.2 4.4V7.4M10.1 10.2C9.5 11.1 8.8 11.7 8 11.8C5.6 11.8 3.6 10.2 3.6 7.8M8 11.8V14M5.6 14H10.4M2.4 2.4L13.6 13.6" />
    </svg>
  );
}

export function HeadphonesIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M3 9.2V8C3 5.2 5.2 3 8 3C10.8 3 13 5.2 13 8V9.2" />
      <rect x="2.2" y="8.8" width="2.6" height="4.2" rx="1" />
      <rect x="11.2" y="8.8" width="2.6" height="4.2" rx="1" />
    </svg>
  );
}

export function HeadphonesOffIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M3 9.2V8C3 6.7 3.5 5.5 4.4 4.6M6.8 3.2C7.2 3.1 7.6 3 8 3C10.8 3 13 5.2 13 8V9.2" />
      <rect x="2.2" y="8.8" width="2.6" height="4.2" rx="1" />
      <path d="M11.2 9.4V13H12.8C13.4 13 13.8 12.6 13.8 12V11.2" />
      <path d="M2.2 2.2L13.8 13.8" />
    </svg>
  );
}

export function ScreenIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <rect x="2" y="2.6" width="12" height="8.2" rx="1" />
      <path d="M5.5 13.4H10.5M8 10.8V13.4" />
    </svg>
  );
}

export function PhoneOffIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M2.5 9.8C5.4 7.4 10.6 7.4 13.5 9.8" />
      <path d="M2.5 9.8L3.8 11.8L5.8 10.7M13.5 9.8L12.2 11.8L10.2 10.7" />
      <path d="M6 4.2L10 6.8M10 4.2L6 6.8" />
    </svg>
  );
}

export function PlusIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <path d="M8 3V13M3 8H13" strokeWidth="1.7" />
    </svg>
  );
}

export function AttachIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M11.6 6.6L6.8 11.4C5.7 12.5 3.9 12.5 2.8 11.4C1.7 10.3 1.7 8.5 2.8 7.4L8.3 1.9C9.1 1.1 10.4 1.1 11.2 1.9C12 2.7 12 4 11.2 4.8L6.1 9.9C5.7 10.3 5 10.3 4.6 9.9C4.2 9.5 4.2 8.8 4.6 8.4L9.2 3.8" />
    </svg>
  );
}

export function SendIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M2.2 8L13.5 2.8L10.5 13.2L7.5 9.2L2.2 8Z" />
      <path d="M13.5 2.8L7.5 9.2" />
    </svg>
  );
}

export function LockIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <rect x="3.5" y="7.2" width="9" height="6.2" rx="1" />
      <path d="M5.5 7.2V5.1C5.5 3.7 6.6 2.6 8 2.6C9.4 2.6 10.5 3.7 10.5 5.1V7.2" />
    </svg>
  );
}

export function ImageIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <rect x="2.2" y="3" width="11.6" height="10" rx="1" />
      <circle cx="5.6" cy="6.2" r="1" fill="currentColor" stroke="none" />
      <path d="M2.8 11.8L6.2 8.4L8.6 10.6L10.6 8.6L13.2 11.6" />
    </svg>
  );
}

export function VideoFileIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <rect x="2" y="3.5" width="8.5" height="9" rx="1" />
      <path d="M10.5 6.5L14 4.5V11.5L10.5 9.5" />
    </svg>
  );
}

export function PlayIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <path d="M5 3.2V12.8L12.6 8L5 3.2Z" fill="currentColor" />
    </svg>
  );
}

export function PauseIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <path d="M5.2 3.4V12.6M10.8 3.4V12.6" strokeWidth="2.4" strokeLinecap="butt" />
    </svg>
  );
}

export function SpeakerIcon(props: IconProps & { muted?: boolean }) {
  const { muted, ...rest } = props;
  return (
    <svg {...base(props.size ?? 12, rest)}>
      <path d="M2.6 6.2H5L8.4 3.4V12.6L5 9.8H2.6V6.2Z" fill="currentColor" />
      {muted ? (
        <path d="M10.6 6L14 9.6M14 6L10.6 9.6" />
      ) : (
        <path d="M10.6 5.6A3.4 3.4 0 0 1 10.6 10.4M12.4 3.8A6 6 0 0 1 12.4 12.2" />
      )}
    </svg>
  );
}

export function FileIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M4 2.2H9.5L12.5 5.2V13.8H4V2.2Z" />
      <path d="M9.5 2.2V5.2H12.5" />
    </svg>
  );
}

export function DownloadIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <path d="M8 2.4V10.4M4.8 7.6L8 10.8L11.2 7.6M2.8 13.4H13.2" />
    </svg>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <path d="M13 4.2V7.5H9.7" />
      <path d="M12.6 7.2A4.8 4.8 0 1 0 11.8 11.2" />
    </svg>
  );
}

export function SearchIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 12, props)}>
      <circle cx="7" cy="7" r="4.3" />
      <path d="M10.3 10.3L13.8 13.8" />
    </svg>
  );
}

export function WarnIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 13, props)}>
      <path d="M8 2.2L14.2 13.2H1.8L8 2.2Z" />
      <path d="M8 6.2V9.4" />
      <circle cx="8" cy="11.4" r="0.6" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function ChevronUpIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)}>
      <path d="M3.5 10L8 5.5L12.5 10" />
    </svg>
  );
}

export function ChevronDownIcon(props: IconProps) {
  return (
    <svg {...base(props.size ?? 11, props)}>
      <path d="M3.5 6L8 10.5L12.5 6" />
    </svg>
  );
}
