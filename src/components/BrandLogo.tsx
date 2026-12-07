interface BrandLogoProps {
  size?: number;
}

/**
 * The Sendme mark (same as logos/export/sendme-logo.svg): blue tile, white
 * spine and two tinted blades forming an S. Shares its tile and construction
 * with the Kairo, Vaulty and Nexo marks.
 */
export function BrandLogo({ size = 32 }: BrandLogoProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 128 128"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className="shrink-0"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="sendme-tile" x1="20" y1="4" x2="108" y2="124" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1D4ED8" />
          <stop offset="100%" stopColor="#0F2A6B" />
        </linearGradient>
      </defs>
      <rect x="4" y="4" width="120" height="120" rx="28" fill="url(#sendme-tile)" />
      <g transform="translate(12.8 12.8) scale(0.8)">
        <polygon points="16,20 48,20 112,108 80,108" fill="#FFFFFF" />
        <polygon points="48,20 114,20 104,44 65.45,44" fill="#BFDBFE" />
        <polygon points="24,84 62.55,84 80,108 14,108" fill="#93C5FD" />
      </g>
    </svg>
  );
}
