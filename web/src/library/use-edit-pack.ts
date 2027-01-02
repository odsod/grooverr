import { useMutation } from "@connectrpc/connect-query";
import { useQueryClient } from "@tanstack/react-query";

import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";

/** Writes what a pack says about itself into its `Pack.ini`. The songs, hearts and lists of each page can say its name. */
export function useEditPack() {
  const queryClient = useQueryClient();
  return useMutation(PackService.method.updatePack, { onSuccess: () => queryClient.invalidateQueries() });
}
