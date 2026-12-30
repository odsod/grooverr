import { WeeklyLine } from "@/components/weekly-line";

const rising = [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129];

export default (
  <div className="flex w-48 flex-col gap-4 rounded-lg border bg-card p-4">
    <WeeklyLine label="Players each week" values={rising} />
    <WeeklyLine label="Players each week" values={[8, 8, 8, 8, 8]} />
    <WeeklyLine label="Players each week" values={[7]} />
    <p className="text-xs text-muted-foreground">No line shows when a site has no numbers.</p>
  </div>
);
