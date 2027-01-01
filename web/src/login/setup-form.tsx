import { useMutation } from "@connectrpc/connect-query";
import { useRouter } from "@tanstack/react-router";
import type { FormEvent } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { SessionService } from "@/gen/api/grooverr/v1/session_service_pb";
import { UserService } from "@/gen/api/grooverr/v1/user_service_pb";

/** The first start: who makes the first user owns the server (ADR-0012). */
export function SetupForm() {
  const router = useRouter();
  const createUser = useMutation(UserService.method.createUser);
  const login = useMutation(SessionService.method.createSession);
  const error = createUser.error ?? login.error;
  const fields = fieldErrors(createUser.error);
  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const id = textOf(form, "name").trim();
    const password = textOf(form, "password");
    try {
      const user = await createUser.mutateAsync({ id, user: { password } });
      await login.mutateAsync({ parent: user.path, session: { password } });
      router.history.push("/library");
    } catch {
      // The form shows it. If the user is made already, the login takes the place of this form.
      await router.invalidate();
    }
  };
  return (
    <Gate title="Welcome">
      <p className="text-muted-foreground">Make the first user. It is the Admin of this server.</p>
      <form onSubmit={submit} className="grid gap-4">
        <Field
          label="Name"
          name="name"
          hint="To log in with, such as alice. It cannot change later."
          error={fields.id}
          autoComplete="username"
          autoCapitalize="none"
          required
          autoFocus
        />
        <Field
          label="Password"
          name="password"
          type="password"
          hint="8 characters or more."
          error={fields["user.password"]}
          autoComplete="new-password"
          required
        />
        {error && Object.keys(fields).length === 0 && <ErrorNotice error={error} />}
        <Button type="submit" disabled={createUser.isPending || login.isPending}>
          Start
        </Button>
      </form>
    </Gate>
  );
}
