# Put the series in an order

From the wish of a person to a list in the game that starts with the series they play most.

The game sorts series by name. Grooverr writes a number into the files, so that the game shows some of them first. It needs the `Editor` role.

## 1. Read the series

Page: `/docs/ListSeries`

`ListSeries` gives them in the order of the game. Those with a `position` come first. `packCount` and `songCount` say how large each is.

If the person wants an order by what they play or like, look at `/docs/ListScores,ListFavorites` too.

## 2. Propose an order

Page: `/docs/OrderSeries`

Call `OrderSeries` with `validateOnly: true`:

```json
{ "series": ["series/itl-59f606", "series/stamina-0a4c1e"], "validateOnly": true }
```

- Name only what moves. All others that have a place stay in their order, after those that you name. So one series alone goes to the top.
- To take the place from a series, name it in `unorderedSeries`. The game then sorts it by name again.
- At most 99 series can have a place. The first ten or so are what a person sees without scrolling, so there is no need to name all.

Show the person the names in `series` of the answer, in that order, and `changedPackCount`. Wait until they agree.

## 3. Do it

Send the same call without `validateOnly`. Either all packs change or none. If it fails with `BLOCKED_BY_PROBLEM`, the error names the folder that a person must correct.

Tell the person that the game shows it at its next start, when it has the files. Their hearts on series stay.

## Later

- A pack that Grooverr downloads joins its series by itself.
- A pack that a person copied into the library is in its series in Grooverr, but not in the game. Call `OrderSeries` with `{}`: the order stays, and the pack joins.
- To take all numbers away, name all series that have a `position` in `unorderedSeries`.
