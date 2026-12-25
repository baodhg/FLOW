import { brandOf } from "./brands";
import type { Brand } from "./brands";

interface LogoProps {
  size?: number;
  isMonochrome?: boolean;
}

const sized = (size: number | undefined) => (size === undefined ? {} : { width: size, height: size });

export function BrandIcon({ brand, size, isMonochrome = false }: LogoProps & { brand: Brand }) {
  const color = isMonochrome || brand.color === "text" ? {} : { color: brand.color };
  return (
    <svg className="fl-icon fl-brand" viewBox={brand.viewBox} style={{ ...sized(size), ...color }} aria-hidden="true">
      <path d={brand.path} />
    </svg>
  );
}

export function AgentBrandIcon({ family, size, isMonochrome }: LogoProps & { family: string | null | undefined }) {
  const brand = brandOf(family);
  if (brand) return <BrandIcon brand={brand} size={size} isMonochrome={isMonochrome} />;
  return (
    <svg className="fl-icon" viewBox="0 0 20 20" style={sized(size)} aria-hidden="true">
      <rect x="2.5" y="2.5" width="15" height="15" rx="4" />
      <path d="M7.8 7.9a2.2 2.2 0 1 1 3.3 1.9c-.7.4-1.1.8-1.1 1.6M10 14v.1" />
    </svg>
  );
}
