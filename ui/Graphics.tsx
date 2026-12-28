const paths = {
  save: 'M12 3v12m-5-5 5 5 5-5M3 14v5a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5',
  library: 'm2 7 10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  globe: 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c-5 5-5 15 0 20 5-5 5-15 0-20Z',
  link: 'M10 13.8a4.5 4.5 0 0 0 6.4 0l4-4a4.5 4.5 0 0 0-6.4-6.4l-2.2 2.2M14 10.2a4.5 4.5 0 0 0-6.4 0l-4 4a4.5 4.5 0 0 0 6.4 6.4l2.2-2.2',
  offline: 'M4 17V6q0-2 2-2h12q2 0 2 2v11M2 17h20v2q0 1-1 1H3q-1 0-1-1z',
  migrate: 'M3 7h18m-5-5 5 5-5 5M21 17H3m5 5-5-5 5-5',
  md: 'M13 2H5a1 1 0 0 0-1 1v18a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1V9L13 2v7h7M7 18v-5l2.5 3 2.5-3v5m4-5v5m-1.5-1.5L16 18l1.5-1.5',
  folder: 'M2 7V5q0-1 1-1h6l2 2h10q1 0 1 1v12q0 1-1 1H3q-1 0-1-1z',
  sliders:
    'M2 6h3m4 0h13M2 12h12m4 0h4M2 18h5m4 0h11M9 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M11 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  down: 'm6 9 6 6 6-6',
  check: 'm4 12 5 5L20 6',
  stop: 'M5 5h14v14H5z',
}
export function Icon({ name, size = 22 }: { name: keyof typeof paths; size?: number }) {
  return (
    <svg
      aria-hidden
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={size > 30 ? 1.45 : 1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  )
}
export function Art() {
  return (
    <svg className="art" aria-hidden viewBox="0 0 290 266">
      <defs>
        <pattern id="dots" width="16" height="16" patternUnits="userSpaceOnUse">
          <circle cx="6" cy="7" r="1.25" fill="#ffb088" />
        </pattern>
        <linearGradient id="paper" x2="0.9" y2=".8">
          <stop stopColor="#ffdfc8" />
          <stop offset="1" stopColor="#ffb995" />
        </linearGradient>
        <g id="sheet">
          <rect
            x="0"
            y="0"
            width="90"
            height="107"
            rx="8"
            stroke="#242223"
            strokeWidth="1.6"
            fill="#fff"
          />
          <path d="M0 18h90" stroke="#ddd9d7" strokeWidth="1.5" />
          {[10, 17, 24].map((x) => (
            <circle key={x} cx={x} cy="9" r="2.15" fill="#fa551b" />
          ))}
          <rect x="10" y="27" width="70" height="43" rx="3" fill="#eeedec" />
          <path d="M10 80h69M10 87h61M10 94h45" stroke="#dbd9d7" strokeWidth="3.5" />
        </g>
      </defs>
      <path d="M80 54h210v144H80z" fill="url(#dots)" />
      <g transform="translate(144 4) skewY(15)">
        <use href="#sheet" />
        <path fill="#c3c1c1" d="M40 37v23l17-11z" />
      </g>
      <g transform="translate(80 19) skewY(15)">
        <use href="#sheet" />
        <rect x="9" y="25" width="71" height="46" fill="white" />
        <path d="M10 31h64M10 40h51M10 49h62M10 58h40" stroke="#d5d3d2" strokeWidth="4" />
      </g>
      <g transform="translate(16 36) skewY(15)">
        <use href="#sheet" />
        <circle cx="29" cy="40" r="6" fill="#d4d1cf" />
        <path fill="#c4c2c2" d="m11 68 21-17 12 8 17-18 18 27z" />
      </g>
      <g stroke="#211f1f" strokeWidth="1.6" strokeLinejoin="round">
        <path
          d="M85 224l10-51q1-7 9-5l32 8 12-12q3-3 10-1l33 9q7 2 5 10l-15 66q-1 7-10 5z"
          fill="#ff9e6d"
        />
        <path
          d="M79 218l-12-32q-3-11 8-8l74 19q8 2 11 10l15 38q4 11-6 8l-76-20q-9-2-14-15Z"
          fill="url(#paper)"
        />
      </g>
      <path
        d="M126 133h15v21h10l-17.5 21L116 154h10z"
        fill="#ff5317"
        stroke="white"
        strokeWidth="4"
        strokeLinejoin="round"
      />
    </svg>
  )
}
