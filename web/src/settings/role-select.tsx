import { ROLE_NAMES } from "@/components/role-names";
import { Select } from "@/components/select";
import { Role } from "@/gen/api/grooverr/v1/role_pb";

/** From what can do the least to what can do all. */
const ROLES = [Role.MEMBER, Role.EDITOR, Role.ADMIN];

type RoleSelectProps = {
  id?: string;
  label?: string;
  value: Role;
  /** The highest one to choose. */
  highest?: Role;
  disabled?: boolean;
  onChoose: (role: Role) => void;
};

export function RoleSelect({ id, label, value, highest = Role.ADMIN, disabled, onChoose }: RoleSelectProps) {
  return (
    <Select
      id={id}
      aria-label={label}
      value={value}
      disabled={disabled}
      onChange={({ target }) => {
        const chosen = ROLES.find((role) => String(role) === target.value);
        if (chosen !== undefined) onChoose(chosen);
      }}
    >
      {ROLES.filter((role) => role <= highest).map((role) => (
        <option key={role} value={role}>
          {ROLE_NAMES[role]}
        </option>
      ))}
    </Select>
  );
}
