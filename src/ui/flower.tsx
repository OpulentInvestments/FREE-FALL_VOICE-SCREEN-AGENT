import { useEffect, useRef } from 'react';

export const colors = {
  lavender: { name: 'Lavender', petals: ['#ece5ff', '#c9b8fc', '#9a7ff0'] },
  candy: { name: 'Candy', petals: ['#ffe4f1', '#ecccf7', '#bfb2fa'] },
  berry: { name: 'Berry', petals: ['#fae3fc', '#e9b1f1', '#c876d8'] },
  rose: { name: 'Rose', petals: ['#ffe5ec', '#ffb8cb', '#ee80a4'] },
  sunset: { name: 'Sunset', petals: ['#ffe2b5', '#ffb5ae', '#dd8cc8'] },
  sunrise: { name: 'Sunrise', petals: ['#ffe6cf', '#ffbf9c', '#f58b6c'] },
  honey: { name: 'Honey', petals: ['#fff3cf', '#ffdc8a', '#f2b445'] },
  aurora: { name: 'Aurora', petals: ['#eafbbd', '#9be8bd', '#4db8a6'] },
  mint: { name: 'Mint', petals: ['#d3f8e5', '#93e6c4', '#3fbf94'] },
  xenode: { name: 'Xenode', petals: ['#cfe6d2', '#9dc9a4', '#6a9a73'] },
  twilight: { name: 'Twilight', petals: ['#e0e7ff', '#b4bcfb', '#7c83ee'] },
  graphite: { name: 'Graphite', petals: ['#f0f2f5', '#c4cad4', '#8d95a3'] },
} as const;
export type Color = keyof typeof colors;

export function Flower({ color, active }: { color: Color; active: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const ctx = canvas.current?.getContext('2d');
    if (!ctx) return;
    const [top, middle, bottom] = colors[color].petals;
    ctx.clearRect(0, 0, 128, 128);
    ctx.save();
    ctx.translate(64, 64);
    const radius = 49;
    const turn = -Math.PI / 2 + .12;
    const petalCount = 7;
    const path = new Path2D();
    for (let step = 0; step <= 140; step += 1) {
      const angle = 2 * Math.PI * step / 140;
      let stretch = 0;
      for (let petal = 0; petal < petalCount; petal += 1) {
        const delta = angle - (turn + 2 * Math.PI * petal / petalCount);
        const side = .595 * Math.sin(delta);
        if (Math.abs(side) < .405 && Math.cos(delta) > 0) {
          stretch += (.595 * Math.cos(delta) + Math.sqrt(.405 ** 2 - side ** 2)) ** 22;
        }
      }
      const distance = Math.min(1.02, stretch ** (1 / 22)) * radius;
      const x = Math.cos(angle) * distance;
      const y = Math.sin(angle) * distance;
      if (step === 0) path.moveTo(x, y);
      else path.lineTo(x, y);
    }
    path.closePath();
    const fill = ctx.createLinearGradient(0, -radius, radius * .18, radius);
    fill.addColorStop(0, top);
    fill.addColorStop(.46, middle);
    fill.addColorStop(1, bottom);
    ctx.shadowColor = bottom;
    ctx.shadowBlur = active ? 18 : 10;
    ctx.fillStyle = fill;
    ctx.fill(path);
    ctx.shadowBlur = 0;
    ctx.clip(path);
    const light = ctx.createRadialGradient(-18, -22, 0, -18, -22, 59);
    light.addColorStop(0, 'rgba(255, 255, 255, .55)');
    light.addColorStop(1, 'rgba(255, 255, 255, 0)');
    ctx.fillStyle = light;
    ctx.fillRect(-64, -64, 128, 128);
    ctx.lineWidth = 4;
    ctx.strokeStyle = 'rgba(255, 255, 255, .43)';
    ctx.stroke(path);
    ctx.restore();
  }, [active, color]);
  return <canvas ref={canvas} width={128} height={128} className={active ? 'blossom active' : 'blossom'} aria-hidden="true" />;
}

