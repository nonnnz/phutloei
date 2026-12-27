import { clsx } from "clsx";
import { Switch as SwitchPrimitive } from "radix-ui";
import { useId, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode } from "react";
import { twMerge } from "tailwind-merge";

const cn = (...c: (string | false | undefined)[]) => twMerge(clsx(c));

export function Button({
  variant = "outline",
  className,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "outline" | "quiet" | "danger" }) {
  const look = {
    primary: "bg-accent text-on-accent hover:brightness-110",
    outline: "border border-line bg-raised hover:border-muted",
    quiet: "text-muted hover:text-ink",
    danger: "border border-line text-danger hover:border-danger",
  }[variant];
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 rounded-md px-3 font-medium whitespace-nowrap disabled:opacity-45",
        look,
        className,
      )}
      {...props}
    />
  );
}

const field = "h-8 rounded-md border border-line bg-raised px-2.5";

export function Input({ className, ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={cn(field, "min-w-0", className)} {...props} />;
}

export function Row({ label, hint, error, children }: {
  label: string;
  hint?: ReactNode;
  error?: string;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex min-h-12 items-center justify-between gap-6 border-b border-line py-2 last:border-0">
      <div className="min-w-0">
        <label htmlFor={id}>{label}</label>
        {hint && <p className="text-[12.5px] text-muted">{hint}</p>}
        {error && <p role="alert" className="text-[12.5px] text-danger">{error}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children(id)}</div>
    </div>
  );
}

export function Toggle({ id, checked, onChange }: { id: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <SwitchPrimitive.Root
      id={id}
      checked={checked}
      onCheckedChange={onChange}
      className="h-5 w-9 rounded-full bg-muted/45 p-0.5 transition-colors data-[state=checked]:bg-accent"
    >
      <SwitchPrimitive.Thumb className="block size-4 rounded-full bg-white transition-transform data-[state=checked]:translate-x-4" />
    </SwitchPrimitive.Root>
  );
}

export function Select<T extends string>({ id, value, options, onChange }: {
  id: string;
  value: T;
  options: readonly (readonly [T, string])[];
  onChange: (v: T) => void;
}) {
  return (
    <select id={id} className={cn(field, "max-w-64 pr-6")} value={value} onChange={(e) => onChange(e.target.value as T)}>
      {options.map(([v, label]) => (
        <option key={v} value={v}>
          {label}
        </option>
      ))}
    </select>
  );
}

export function Slider({ id, value, min, max, step, format, onChange }: {
  id: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format: (v: number) => string;
  onChange: (v: number) => void;
}) {
  return (
    <>
      <input
        id={id}
        type="range"
        className="w-40 accent-accent"
        {...{ min, max, step, value }}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <output htmlFor={id} className="w-16 text-right text-muted tabular-nums">
        {format(value)}
      </output>
    </>
  );
}

export function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="mb-7">
      {title && <h2 className="mb-1 font-medium">{title}</h2>}
      <div className="border-t border-line">{children}</div>
    </section>
  );
}
