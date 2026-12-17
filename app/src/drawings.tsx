// Araç tiplerinin üstten görünüş çizimleri (teknik resim tarzı).
// viewBox: 0 0 220 140, burun yukarıda.

function SpanDim({ x1, x2, y, label }: { x1: number; x2: number; y: number; label: string }) {
  return (
    <g>
      <path class="dim" d={`M${x1} ${y - 5}V${y + 5}M${x2} ${y - 5}V${y + 5}M${x1} ${y}H${x2}`} />
      <path class="dim" d={`M${x1} ${y}l6 -2.5v5zM${x2} ${y}l-6 -2.5v5z`} />
      <text class="dimtext" x={(x1 + x2) / 2} y={y - 4} text-anchor="middle">{label}</text>
    </g>
  );
}

export function FixedWing() {
  return (
    <svg viewBox="0 0 220 140" aria-hidden="true">
      <SpanDim x1={20} x2={200} y={14} label="b" />
      {/* gövde */}
      <path class="draw" d="M110 28c4 0 6 6 6 14v74c0 5-2 8-6 8s-6-3-6-8V42c0-8 2-14 6-14z" />
      {/* kanat: hafif sivrilen, ok açısız */}
      <path class="draw" d="M104 52L22 58v12l82 6M116 52l82 6v12l-82 6" />
      {/* yatay kuyruk */}
      <path class="draw" d="M105 108l-30 4v8l30 2M115 108l30 4v8l-30 2" />
      {/* kanatçık (aileron) menteşe çizgileri */}
      <path class="dim" d="M40 68.6l32 2.4M180 68.6l-32 2.4" />
    </svg>
  );
}

export function Multirotor() {
  // [motor x, motor y, kutu köşesi x, kutu köşesi y]
  const arms: [number, number, number, number][] = [
    [62, 34, 96, 60], [158, 34, 124, 60], [62, 114, 96, 88], [158, 114, 124, 88],
  ];
  return (
    <svg viewBox="0 0 220 140" aria-hidden="true">
      <SpanDim x1={62} x2={158} y={10} label="d" />
      {arms.map(([x, y, cx, cy]) => (
        <g key={`${x}-${y}`}>
          <path class="draw" d={`M${cx} ${cy}L${x} ${y}`} />
          <circle class="disc" cx={x} cy={y} r={22} />
          <circle class="draw" cx={x} cy={y} r={4} />
        </g>
      ))}
      <rect class="draw" x={96} y={60} width={28} height={28} />
      {/* burun yönü */}
      <path class="dim" d="M110 60v-8M106 56l4-4 4 4" />
    </svg>
  );
}

export function Vtol() {
  const rotors: [number, number][] = [[64, 38], [156, 38], [64, 110], [156, 110]];
  return (
    <svg viewBox="0 0 220 140" aria-hidden="true">
      <SpanDim x1={14} x2={206} y={14} label="b" />
      {/* bom (boom) kolları */}
      <path class="draw" d="M64 22V126M156 22V126" />
      {rotors.map(([x, y]) => (
        <g key={`${x}-${y}`}>
          <circle class="disc" cx={x} cy={y} r={16} />
          <circle class="draw" cx={x} cy={y} r={3} />
        </g>
      ))}
      {/* gövde */}
      <path class="draw" d="M110 30c4 0 6 6 6 14v66c0 4-2 7-6 7s-6-3-6-7V44c0-8 2-14 6-14z" />
      {/* kanat */}
      <path class="draw" d="M104 66L16 70v11l88 4M116 66l88 4v11l-88 4" />
      {/* V kuyruk */}
      <path class="draw" d="M106 112l-16 10M114 112l16 10" />
      {/* itici pervane */}
      <path class="draw" d="M100 124h20" />
    </svg>
  );
}
