import type { Money, Period } from "@govsim/contracts";

export function toMajor(value: number, minorUnit: number): number {
  return value / 10 ** minorUnit;
}

export function fromMajor(value: number, minorUnit: number): Money {
  return Math.round(value * 10 ** minorUnit) as Money;
}

export function formatMoney(
  value: number,
  currency: string,
  minorUnit: number,
  options: { compact?: boolean; sign?: boolean } = {},
): string {
  const formatter = new Intl.NumberFormat("es-ES", {
    style: "currency",
    currency,
    maximumFractionDigits: options.compact ? 1 : 0,
    notation: options.compact ? "compact" : "standard",
    signDisplay: options.sign ? "exceptZero" : "auto",
  });
  return formatter.format(toMajor(value, minorUnit));
}

export function formatNumber(value: number, digits = 0): string {
  return new Intl.NumberFormat("es-ES", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  }).format(value);
}

export function formatRate(value: number, digits = 1): string {
  return `${new Intl.NumberFormat("es-ES", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  }).format(value * 100)} %`;
}

export function formatPeriod(period: Period): string {
  return `T${period.quarter} ${period.year}`;
}

export function formatPp(value: number, digits = 1): string {
  return `${value >= 0 ? "+" : ""}${new Intl.NumberFormat("es-ES", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  }).format(value * 100)} pp`;
}

export function formatDeltaMoney(
  value: number,
  currency: string,
  minorUnit: number,
  compact = true,
): string {
  return formatMoney(value, currency, minorUnit, { compact, sign: true });
}
