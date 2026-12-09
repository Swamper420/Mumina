import type { ReactNode, SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 16, children, ...rest }: IconProps & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.4}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      {...rest}
    >
      {children}
    </svg>
  );
}

export function BrushIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M13.8 2.2c-.6-.6-1.6-.5-2.2.2L6.9 7.7l1.4 1.4 5.3-4.7c.7-.6.8-1.6.2-2.2Z" />
      <path d="M6.2 8.4c-1.6 0-2.7 1.2-2.7 2.8 0 1-.6 1.8-1.6 2.3 2.8.9 6 .2 6.1-2.6" />
    </Svg>
  );
}

export function EraserIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M9.6 2.6 13.4 6.4c.4.4.4 1 0 1.4L8 13.2H5.2L2.6 10.6c-.4-.4-.4-1 0-1.4l5.6-6.6c.4-.4 1-.4 1.4 0Z" />
      <path d="M5.4 6.6 10 11.2" />
      <path d="M8 13.2h5.5" />
    </Svg>
  );
}

export function BucketIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M6.8 2.2 12.6 8 7.4 13.2 1.6 7.4Z" />
      <path d="M1.8 7.6h10.6" />
      <path d="M4.6 1.4l2.2 2.2" />
      <path d="M14 10.2c.7.9 1 1.6 1 2.1a1 1 0 0 1-2 0c0-.5.3-1.2 1-2.1Z" fill="currentColor" />
    </Svg>
  );
}

export function PickerIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10.4 2.6a1.7 1.7 0 0 1 2.4 0l.6.6a1.7 1.7 0 0 1 0 2.4l-1.6 1.6-3-3Z" />
      <path d="M8.8 4.2 3.2 9.8 2.6 13.4l3.6-.6 5.6-5.6" />
    </Svg>
  );
}

export function LineIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M2.5 13.5 13.5 2.5" />
    </Svg>
  );
}

export function RectIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="2.5" y="3.5" width="11" height="9" rx="0.5" />
    </Svg>
  );
}

export function EllipseIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <ellipse cx="8" cy="8" rx="5.8" ry="4.6" />
    </Svg>
  );
}

export function UndoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M5.5 3 2.5 6l3 3" />
      <path d="M2.8 6h6.7a4 4 0 0 1 0 8H7" />
    </Svg>
  );
}

export function RedoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10.5 3l3 3-3 3" />
      <path d="M13.2 6H6.5a4 4 0 0 0 0 8H9" />
    </Svg>
  );
}

export function TrashIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M2.5 4h11" />
      <path d="M6 4V2.6h4V4" />
      <path d="M3.8 4l.7 9.4h7l.7-9.4" />
      <path d="M6.6 6.5v4.6M9.4 6.5v4.6" />
    </Svg>
  );
}

/** Easel with a pencil: the Draw & Guess button/icon. */
export function SketchIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="2" y="2" width="12" height="9" rx="1" />
      <path d="M5 14l1.6-3M11 14l-1.6-3" />
      <path d="M5 8.2 9.6 3.8l1.4 1.4-4.6 4.4-1.8.4Z" />
    </Svg>
  );
}
