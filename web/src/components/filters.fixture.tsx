import { ChoiceFilter, Filters, LevelFilter, ToggleFilter } from "@/components/filters";

const nothing = () => {};
const tags = [
  { value: "stream", name: "stream" },
  { value: "technical", name: "technical" },
];

export default (
  <>
    <Filters onClear={undefined}>
      <LevelFilter onChange={nothing} />
      <ChoiceFilter name="Tag" options={tags} value={undefined} onChange={nothing} />
      <ToggleFilter name="Also what I have" isOn={false} onChange={nothing} />
    </Filters>
    <Filters onClear={nothing}>
      <LevelFilter min={9} max={11} onChange={nothing} />
      <ChoiceFilter name="Tag" options={tags} value="technical" onChange={nothing} />
      <ToggleFilter name="Also what I have" isOn onChange={nothing} />
    </Filters>
    <p className="text-xs text-muted-foreground">A choice without options does not show.</p>
  </>
);
