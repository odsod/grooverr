import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";

export default (
  <Dialog defaultOpen>
    <DialogContent title="Delete the pack?">
      <p>Its 24 songs go too. Nobody can take this back.</p>
      <Button>Delete</Button>
    </DialogContent>
  </Dialog>
);
