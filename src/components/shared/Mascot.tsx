import React from "react";
import OmiliaLogo from "../icons/OmiliaLogo";

interface MascotProps {
  /** Height in px. */
  size: number;
  /** Wave once on arrival, or high-five (re-key it to play again). */
  animation?: "wave" | "slap" | null;
}

/** Omilia's mark, with the existing onboarding arrival animations. */
export const Mascot: React.FC<MascotProps> = ({ size, animation = null }) => (
  <span
    style={{ width: size, height: size }}
    className={`relative block origin-center select-none ${animation === "wave" ? "animate-wave" : animation === "slap" ? "animate-slap" : ""}`}
  >
    <OmiliaLogo width={size} height={size} className="rounded-[20%]" />
  </span>
);
