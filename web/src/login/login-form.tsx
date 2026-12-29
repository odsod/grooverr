import { useMutation } from "@connectrpc/connect-query";
import { useRouter } from "@tanstack/react-router";
import type { FormEvent } from "react";

import { Field, textOf } from "@/components/field";
import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { SessionService } from "@/gen/api/grooverr/v1/session_service_pb";

/** Asks who it is, and goes to the page `next`. */
export function LoginForm({ next }: { next: string }) {
  const router = useRouter();
  const login = useMutation(SessionService.method.createSession, {
    onSuccess: () => router.history.push(next),
  });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    login.mutate({ parent: `users/${textOf(form, "name")}`, session: { password: textOf(form, "password") } });
  };
  return (
    <Gate title="Log in">
      <form onSubmit={submit} className="grid gap-4">
        <Field label="Name" name="name" autoComplete="username" autoCapitalize="none" required autoFocus />
        <Field label="Password" name="password" type="password" autoComplete="current-password" required />
        {login.error && <ErrorNotice error={login.error} />}
        <Button type="submit" disabled={login.isPending}>
          Log in
        </Button>
      </form>
    </Gate>
  );
}
