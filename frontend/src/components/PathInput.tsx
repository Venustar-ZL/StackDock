import React from 'react';
import { inputClass } from './UiPrimitives';

/** A path that does not fit shows its end, which tells folders apart, until it is edited. */
export function PathInput({
  value,
  onChange,
  placeholder,
}: {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
}) {
  const ref = React.useRef<HTMLInputElement>(null);
  const showEnd = () => {
    if (ref.current) ref.current.scrollLeft = ref.current.scrollWidth;
  };
  React.useLayoutEffect(() => {
    if (document.activeElement !== ref.current) showEnd();
  }, [value]);
  return (
    <input
      ref={ref}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      onBlur={showEnd}
      title={value || undefined}
      placeholder={placeholder}
      className={`${inputClass} font-mono-code`}
    />
  );
}
