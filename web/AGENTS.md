# Web page: Agent Instructions

Read [ADR-0015](../docs/adr/0015-web-stack.md) for the parts and [ADR-0032](../docs/adr/0032-look.md) for the look.

| To                           | Use                                                  |
| ---------------------------- | ---------------------------------------------------- |
| See the page                 | `mise run dev` for a server, then `mise run web:dev` |
| See each component           | `mise run web:cosmos`                                |
| Check after an edit          | `mise run check:web`                                 |
| Run the flows of a person    | `mise run test:web`                                  |
| See what a change looks like | `mise run web:pictures before`, change, `after`      |

## Look

- **The frame is loud, the data is calm.** Glow and gloss are only for the logo, the background, what is selected, the chips of a level
  and the main button. A table, a form and a text have none.
- **The logo is small** in the top bar, and lines up with the content. There it is the variant `small`, without the chrome. Only the login
  shows it large and centered.
- **Fonts:** `font-title` is for the name of a page, `font-display` for menus, buttons, levels and names, `font-sans` for all else.
- **The values are in [`tokens.css`](src/styles/tokens.css)**, for both modes in one line. A component never asks which mode is on.
- **A new look is a variant** of a component, with its place in the fixture. Never a style for one page.
- **A shared component is in `src/components/`** and has one `.fixture.tsx` beside it that shows all its states at once. `ui/` has those of
  shadcn/ui, which we change to our tokens.
- **Before you change how something looks,** take pictures. Show the sheet of the difference to the maintainer.
- Text says what to do in simple English. An empty page says why it is empty.

## Code

The model to copy is Library: [`_app.library.tsx`](src/routes/_app.library.tsx) and [`src/library/`](src/library/). Each place uses
[`Page`](src/components/page.tsx), and the places and patterns are in [ADR-0033](../docs/adr/0033-places-and-patterns.md).

- **State has one home:** the server's in Query, the filter and the open item in the address, the rest in its component.
- **Compute, do not store.** What follows from props, state or data is computed while rendering.
- **An effect is only for something outside React,** such as the title of the window, a timer or a subscription. An answer to a click
  belongs in the handler. To start again with new data, use a `key`.
- **Call the API with `@connectrpc/connect-query`.** Use a client by hand only for what it cannot do, such as several pages in one query.
- **No casts.** Narrow the type with a check, or correct it where it comes from.
- **`memo`, `useMemo` and `useCallback` only with a reason that you can measure,** such as the rows of a long list.
- **Return early.** One component does one thing, and a function without React is outside the component.
- **Unknown is not zero.** Show `UNKNOWN` for a field that is not set (`isFieldSet`).
- A shortcut is in [`shortcuts.ts`](src/shortcuts.ts), and has a button too.

## Tests

- A flow that a person does: Playwright in `e2e/`, against the real program with made-up songs. Find things by role and name.
- **No test asks a real site.** [`server.ts`](e2e/server.ts) cuts the program off from them, and a flow that needs one gives its answer itself.
- A function with rules: Vitest beside it. No test of how a component is built inside.
