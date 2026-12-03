interface GravSpaceMarkProps {
  size?: number
  variant?: 'tile' | 'mark'
  className?: string
  title?: string
}

export function GravSpaceMark({
  size = 32,
  variant = 'tile',
  className = '',
  title = 'GravSpace',
}: GravSpaceMarkProps) {
  if (variant === 'mark') {
    return (
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 0 256 256"
        width={size}
        height={size}
        role="img"
        aria-label={title}
        className={className}
      >
        <path
          className="fill-[#173A40] dark:fill-[#F1F5F4]"
          d="M 128 28 L 194 94 L 166 122 L 128 84 L 84 128 L 128 172 L 172 128 H 228 L 128 228 L 28 128 Z"
        />
        <polygon
          className="fill-[#4FB8B2] dark:fill-[#60D7CF]"
          points="128,104 152,128 128,152 104,128"
        />
      </svg>
    )
  }

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 256 256"
      width={size}
      height={size}
      role="img"
      aria-label={title}
      className={className}
    >
      <rect x="0" y="0" width="256" height="256" rx="56" fill="#101D22" />
      <g transform="translate(128,128) scale(0.72) translate(-128,-128)">
        <path
          fill="#F1F5F4"
          d="M 128 28 L 194 94 L 166 122 L 128 84 L 84 128 L 128 172 L 172 128 H 228 L 128 228 L 28 128 Z"
        />
        <polygon fill="#60D7CF" points="128,104 152,128 128,152 104,128" />
      </g>
    </svg>
  )
}
