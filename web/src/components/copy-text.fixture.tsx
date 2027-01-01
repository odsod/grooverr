import { CopyText } from "@/components/copy-text";
import { Button } from "@/components/ui/button";

export default (
  <>
    <CopyText name="A prompt" rows={3} text="Help me start my simfile library with Grooverr." />
    <CopyText
      name="A key"
      rows={2}
      text={"export GROOVERR_URL=http://localhost:9481\nexport GROOVERR_API_KEY=grv_made_up"}
    >
      <Button>Done</Button>
    </CopyText>
  </>
);
