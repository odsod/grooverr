import { madeUpPack, madeUpSongs } from "@/sync/made-up-songs";
import { SongSyncCard } from "@/sync/song-sync";

export default (
  <div className="flex flex-wrap items-start gap-4">
    {madeUpSongs.map((song, index) => (
      <div key={song.path} className="w-80 max-w-full rounded-lg border bg-card p-3">
        <SongSyncCard
          song={song}
          pack={madeUpPack}
          // The last is as a Member sees it.
          onSet={index < madeUpSongs.length - 1 ? () => {} : undefined}
          onRestore={index === 2 ? () => {} : undefined}
        />
      </div>
    ))}
  </div>
);
