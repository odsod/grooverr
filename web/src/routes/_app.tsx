import { useMutation } from "@connectrpc/connect-query";
import { useHotkey } from "@tanstack/react-hotkeys";
import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute, Outlet, redirect, retainSearchParams, useRouter } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";

import { isSignedOut, meQuery, onSessionEnd } from "@/api/client";
import { ErrorNotice } from "@/components/notice";
import { PlaceBar } from "@/components/places";
import { ShortcutList } from "@/components/shortcut-list";
import { TopBar } from "@/components/top-bar";
import { DownloadsSign } from "@/discover/downloads-sign";
import { useDownloadWatch } from "@/discover/use-downloads";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { SessionService } from "@/gen/api/grooverr/v1/session_service_pb";
import { PreviewFrame } from "@/preview/preview-frame";
import { PreviewProvider } from "@/preview/use-preview";
import { HealthSign } from "@/settings/health-sign";
import { JobsSign } from "@/settings/jobs-sign";
import { loadState } from "@/settings/load-state";
import { useSongFolderWatch } from "@/settings/use-song-folders";
import { shortcuts } from "@/shortcuts";
import { type PlayStyle, readPlayStyle } from "@/songs/play-style";

/** `player` is whose picks show. Not set for your own. `style` is one pad or two. */
type AppSearch = { player?: string | undefined; style?: PlayStyle | undefined };

/** All pages with data are below this route, so nobody sees one without a login. */
export const Route = createFileRoute("/_app")({
  validateSearch: ({ player, style }: Record<string, unknown>): AppSearch => ({
    ...(typeof player === "string" && { player }),
    ...(readPlayStyle(style) && { style: readPlayStyle(style) }),
  }),
  // Both go along from page to page.
  search: { middlewares: [retainSearchParams(["player", "style"])] },
  beforeLoad: async ({ context, location }) => {
    try {
      await loadState(context.queryClient);
    } catch (error) {
      if (isSignedOut(error)) throw redirect({ to: "/login", search: { next: location.href } });
      throw error;
    }
  },
  component: App,
});

function App() {
  const router = useRouter();
  // Another tab can log out, or log in as somebody else.
  const { data: me } = useSuspenseQuery({ ...meQuery, refetchOnWindowFocus: "always" });
  const [helpIsOpen, setHelpIsOpen] = useState(false);
  useDownloadWatch();
  useSongFolderWatch();
  useHotkey(shortcuts.help, () => setHelpIsOpen(true));

  // The data on the page is that of one user, so another one starts with none.
  const [user] = useState(me.path);
  useEffect(() => {
    if (user !== me.path) window.location.reload();
  }, [user, me.path]);

  // A new load of the page forgets the data of this user.
  const leave = useCallback(
    (next?: string) => {
      const search = next === undefined ? {} : { next };
      window.location.assign(router.buildLocation({ to: "/login", search }).href);
    },
    [router],
  );
  useEffect(() => onSessionEnd(() => leave(router.state.location.href)), [leave, router]);

  const logout = useMutation(SessionService.method.deleteSession, { onSuccess: () => leave() });
  return (
    <div className="backdrop flex h-dvh flex-col">
      <TopBar
        user={me}
        signs={
          <>
            <JobsSign />
            <DownloadsSign />
            {/* Who cannot correct it needs no sign. */}
            {me.role === Role.ADMIN && <HealthSign />}
          </>
        }
        onHelp={() => setHelpIsOpen(true)}
        onLogout={() => logout.mutate({ path: "users/me/sessions/current" })}
      />
      {logout.error && <ErrorNotice error={logout.error} className="m-3" />}
      <PreviewProvider>
        <PreviewFrame>
          <Outlet />
        </PreviewFrame>
      </PreviewProvider>
      <PlaceBar />
      <ShortcutList open={helpIsOpen} onOpenChange={setHelpIsOpen} />
    </div>
  );
}
