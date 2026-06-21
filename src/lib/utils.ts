import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Tailwind-aware className combiner (shadcn convention). */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/** A dotted placeholder for hidden/sensitive content. */
export function maskDots(len: number, max = 18): string {
  const n = Math.max(4, Math.min(len || 8, max));
  return "•".repeat(n);
}
