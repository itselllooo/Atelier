import { icons, type IconName, type IconShape } from './icons';

export type { IconName };

interface IconProps {
  name: IconName;
  size: number;
}

/** Takes the color of the text around it. Decorative: the words next to it, or
 * the button's label, carry the meaning. */
export function Icon({ name, size }: IconProps) {
  const shape: IconShape = icons[name];
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {shape.fill && <path d={shape.fill} fill="currentColor" />}
      {shape.stroke && (
        <path d={shape.stroke} stroke="currentColor" strokeWidth={shape.strokeWidth} />
      )}
    </svg>
  );
}
