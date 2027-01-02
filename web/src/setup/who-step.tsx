import { counted } from "@/components/counted";
import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { GameProfile } from "@/gen/api/grooverr/v1/game_profile_pb";

type WhoStepProps = {
  profiles: GameProfile[];
  /** Not set if there is only one game. */
  gameName: (path: string) => string | undefined;
  /** A player, or empty for none of them. */
  onChoose: (player: string) => void;
  isBusy: boolean;
  error: unknown;
};

/** Asks which player the first user is, so that their hearts, lists and scores show. */
export function WhoStep({ profiles, gameName, onChoose, isBusy, error }: WhoStepProps) {
  // A person with profiles in several games is there one time.
  const players = Map.groupBy(profiles, ({ player }) => player);
  return (
    <Gate title="Who are you?">
      <p className="text-muted-foreground">Then your hearts, lists and scores show.</p>
      <ul aria-label="Players" className="grid gap-2">
        {[...players].map(([player, own]) => (
          <li key={player}>
            <Button
              variant="outline"
              className="h-auto w-full justify-between gap-3 px-3 py-2"
              disabled={isBusy}
              onClick={() => onChoose(player)}
            >
              <span className="min-w-0 truncate font-medium">{own[0]?.displayName}</span>
              <span className="shrink-0 text-muted-foreground tabular-nums">
                {[...own.map(({ game }) => gameName(game)), counted(playsOf(own), "play")].filter(Boolean).join(" · ")}
              </span>
            </Button>
          </li>
        ))}
      </ul>
      {error !== null && <ErrorNotice error={error} />}
      <Button variant="ghost" disabled={isBusy} onClick={() => onChoose("")}>
        None of them
      </Button>
    </Gate>
  );
}

function playsOf(profiles: GameProfile[]): number {
  return profiles.reduce((sum, { playCount }) => sum + playCount, 0);
}
