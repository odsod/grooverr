import { ChoiceFilter, FilterLabels, Filters, LevelFilter, NameFilter, ToggleFilter } from "@/components/filters";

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
      <ToggleFilter name="Not in my library" isOn={false} onChange={nothing} />
    </Filters>
    <Filters onClear={nothing}>
      <LevelFilter min={9} max={11} onChange={nothing} />
      <LevelFilter name="Plays like" first={7} min={11} max={11} onChange={nothing} />
      <ChoiceFilter name="Tag" options={tags} value="technical" onChange={nothing} />
      <ToggleFilter name="Not in my library" isOn onChange={nothing} />
    </Filters>
    <Filters onClear={nothing} wraps>
      <NameFilter name="Event" options={tags} value={undefined} onChange={nothing} />
      <NameFilter name="Step artist" options={tags} value="stream" onChange={nothing} />
      <LevelFilter min={9} max={11} onChange={nothing} />
    </Filters>
    <FilterLabels
      labels={["Lantern Cup 2026", "Level 9–11", "Not in my library"].map((text) => ({ text, onRemove: nothing }))}
    />
    <p className="text-xs text-muted-foreground">A choice without options does not show.</p>
  </>
);
