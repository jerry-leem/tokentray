import type { CSSProperties } from "react";

interface IconProps {
  name: string;
  className?: string;
  size?: number;
  filled?: boolean;
  ariaLabel?: string;
}

export default function Icon({
  name,
  className = "",
  size,
  filled = false,
  ariaLabel,
}: IconProps) {
  const style: CSSProperties = {
    ...(size !== undefined ? { fontSize: `${size}px` } : {}),
    ...(filled ? { fontVariationSettings: "'FILL' 1" } : {}),
  };
  return (
    <span
      className={`material-symbols-rounded select-none ${className}`}
      style={style}
      role={ariaLabel !== undefined ? "img" : undefined}
      aria-label={ariaLabel}
      aria-hidden={ariaLabel !== undefined ? undefined : true}
    >
      {name}
    </span>
  );
}