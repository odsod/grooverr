import { useMutation } from "@connectrpc/connect-query";
import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { UserService } from "@/gen/api/grooverr/v1/user_service_pb";
import { BOX, Section } from "@/settings/section";
import { LOGINS } from "@/settings/use-account";

export function PasswordForm() {
  const { data: me } = useSuspenseQuery(meQuery);
  const queryClient = useQueryClient();
  const save = useMutation(UserService.method.updateUser, {
    onSuccess: () => queryClient.invalidateQueries({ queryKey: LOGINS }),
  });
  const problem = fieldErrors(save.error)["user.password"];
  return (
    <Section title="Password" note="A new one logs you out everywhere else, such as on a lost phone.">
      <form
        className={`${BOX} grid gap-3 p-3`}
        onSubmit={(event) => {
          event.preventDefault();
          const form = event.currentTarget;
          const password = textOf(new FormData(form), "password");
          save.mutate({ path: "users/me", user: { password } }, { onSuccess: () => form.reset() });
        }}
      >
        {/* A password manager needs to know whose password it is. */}
        <input type="hidden" name="username" autoComplete="username" value={me.path.replace("users/", "")} />
        <Field
          label="New password"
          name="password"
          type="password"
          hint="8 characters or more."
          error={problem}
          autoComplete="new-password"
          required
        />
        <div className="flex items-center justify-end gap-3">
          {save.isSuccess && <output className="text-primary">Your password is changed.</output>}
          <Button type="submit" variant="outline" disabled={save.isPending}>
            Change password
          </Button>
        </div>
      </form>
      {save.error && problem === undefined && <ErrorNotice error={save.error} />}
    </Section>
  );
}
