type TrayIconState = "idle" | "recording" | "transcribing";

/** Monochrome preview of the native O tray mark and its activity indicators. */
const TrayIcon = ({
  state,
  size,
}: {
  state: TrayIconState;
  size: number | string;
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 128 128"
    aria-hidden="true"
    xmlns="http://www.w3.org/2000/svg"
  >
    <ellipse
      cx="64"
      cy="64"
      rx="28"
      ry="36"
      fill="none"
      stroke="currentColor"
      strokeWidth="12"
    />
    {state === "recording" && (
      <circle cx="101" cy="27" r="13" fill="currentColor" />
    )}
    {state === "transcribing" &&
      [43, 64, 85].map((cx) => (
        <circle key={cx} cx={cx} cy="114" r="6" fill="currentColor" />
      ))}
  </svg>
);

export default TrayIcon;
