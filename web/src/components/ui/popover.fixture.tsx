import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

export default (
  <Popover defaultOpen>
    <PopoverTrigger asChild>
      <Button variant="outline">More about it</Button>
    </PopoverTrigger>
    <PopoverContent align="start">Some words that explain it.</PopoverContent>
  </Popover>
);
