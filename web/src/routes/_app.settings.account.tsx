import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useState } from "react";

import { meQuery } from "@/api/client";
import { Page } from "@/components/page";
import { Switch } from "@/components/ui/switch";
import { setSeriesNumbers, showsSeriesNumbers } from "@/library/series-numbers";
import { NoPlayer } from "@/players/no-player";
import { SiteLinks } from "@/players/site-links";
import { ApiKeys } from "@/settings/api-keys";
import { Logins } from "@/settings/logins";
import { NameForm } from "@/settings/name-form";
import { PasswordForm } from "@/settings/password-form";
import { BOX, Section } from "@/settings/section";
import { Thanks } from "@/settings/thanks";

export const Route = createFileRoute("/_app/settings/account")({ component: Account });

/** What belongs to the person: their login, their keys, and how this browser shows things. */
function Account() {
  return (
    <Page from="Settings" title="Account">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="grid max-w-3xl gap-6">
          <ThisBrowser />
          <NameForm />
          <PasswordForm />
          <OnSites />
          <ApiKeys />
          <Logins />
          <Thanks />
        </div>
      </div>
    </Page>
  );
}

function OnSites() {
  const { data: me } = useSuspenseQuery(meQuery);
  return (
    <Section
      title="You on other sites"
      note="Link your player on a site, and the plays that it has show in your scores. Grooverr reads what everybody can see there, and sends nothing. The game sends your scores, and your key stays in it."
    >
      <div className={`${BOX} divide-y`}>
        {me.player === "" ? (
          <p className="p-3">
            <NoPlayer />
          </p>
        ) : (
          <SiteLinks player={me.player} />
        )}
      </div>
    </Section>
  );
}

function ThisBrowser() {
  const [numbers, setNumbers] = useState(showsSeriesNumbers);
  return (
    <Section title="In this browser">
      <label htmlFor="series-numbers" className={`${BOX} flex items-center gap-3 p-3`}>
        <span className="flex-1">
          <span className="block font-medium">Numbers of series</span>
          <span className="block text-muted-foreground">
            Show “1 Classics” and not “Classics”. It is the place of the series in the game.
          </span>
        </span>
        <Switch
          id="series-numbers"
          checked={numbers}
          onCheckedChange={(show) => {
            setSeriesNumbers(show);
            setNumbers(show);
          }}
        />
      </label>
    </Section>
  );
}
