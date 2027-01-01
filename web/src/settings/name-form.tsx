import { useMutation } from "@connectrpc/connect-query";
import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { meQuery } from "@/api/client";
import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { UserService } from "@/gen/api/grooverr/v1/user_service_pb";
import { BOX, Section } from "@/settings/section";

/** The name that shows, and the password. */
export function NameForm() {
  const { data: me } = useSuspenseQuery(meQuery);
  const queryClient = useQueryClient();
  const rename = useMutation(UserService.method.updateUser, {
    onSuccess: () => queryClient.invalidateQueries({ queryKey: meQuery.queryKey }),
  });
  const problem = fieldErrors(rename.error)["user.display_name"];
  return (
    <Section title="Name" note={`You log in as ${me.path.replace("users/", "")}. That cannot change.`}>
      <form
        className={`${BOX} flex items-end gap-2 p-3`}
        onSubmit={(event) => {
          event.preventDefault();
          const displayName = textOf(new FormData(event.currentTarget), "name").trim();
          rename.mutate({ path: "users/me", user: { displayName } });
        }}
      >
        <div className="flex-1">
          <Field
            label="Name to show"
            name="name"
            defaultValue={me.displayName}
            error={problem}
            autoComplete="off"
            required
          />
        </div>
        {rename.isSuccess && <output className="self-center text-primary">Saved.</output>}
        <Button type="submit" variant="outline" disabled={rename.isPending}>
          Save
        </Button>
      </form>
      {rename.error && problem === undefined && <ErrorNotice error={rename.error} />}
    </Section>
  );
}
