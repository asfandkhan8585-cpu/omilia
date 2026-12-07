import { useTranslation } from "react-i18next";
import logo from "../../assets/omilia-logo.svg";

const OmiliaLogo = ({
  width = 40,
  height = width,
  className,
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
}) => {
  const { t } = useTranslation();
  return (
    <img
      src={logo}
      width={width}
      height={height}
      className={className}
      alt={t("onboarding.done.panel.name")}
      draggable={false}
    />
  );
};

export default OmiliaLogo;
