import React from "react";
import { usePermissions } from "./usePermissions";
import { Permissions } from "./screens/Permissions";

/** A returning user's permissions remain independent of speech packs. */
export const ReturningPermissions: React.FC<{ onComplete: () => void }> = ({
  onComplete,
}) => {
  const permissions = usePermissions(false);
  if (!permissions.checked) return null;
  return <Permissions permissions={permissions} onContinue={onComplete} />;
};
