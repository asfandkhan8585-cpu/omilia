import { useTranslation } from "react-i18next";

const OmiliaWordmark = ({
  width,
  className,
}: {
  width?: number;
  className?: string;
}) => {
  const { t } = useTranslation();
  return (
    <svg
      width={width}
      className={`text-logo-primary ${className ?? ""}`}
      viewBox="0 0 180 52"
      role="img"
      aria-label={t("onboarding.done.panel.name")}
      xmlns="http://www.w3.org/2000/svg"
    >
      <text
        x="2"
        y="40"
        fill="currentColor"
        fontFamily="system-ui, sans-serif"
        fontSize="44"
        fontWeight="750"
        letterSpacing="-2"
      >
        {t("onboarding.done.panel.name")}
      </text>
    </svg>
  );
};

export default OmiliaWordmark;
