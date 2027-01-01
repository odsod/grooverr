import { DownloadIcon, HeartPulseIcon } from "lucide-react";

import { Sign } from "@/components/sign";

export default (
  <div className="flex gap-2">
    <Sign name="Downloads" icon={DownloadIcon} wrongWord="failed">
      Nothing yet.
    </Sign>
    <Sign name="Downloads" icon={DownloadIcon} working={2} wrongWord="failed">
      Two are on their way.
    </Sign>
    <Sign name="Downloads" icon={DownloadIcon} working={2} wrong={1} wrongWord="failed">
      Two are on their way, and one has failed.
    </Sign>
    <Sign name="Health" icon={HeartPulseIcon} wrong={1} wrongWord="to correct">
      A site has changed.
    </Sign>
  </div>
);
