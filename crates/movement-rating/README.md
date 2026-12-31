# movement-rating

Rates how hard a `dance-single` chart is, from where and when each foot lands. 12.0 to 12.99 is a 12 on the scale of ITG.

## Where it comes from

The formula and the script that fits it are from [itg-3d-dancing-bot](https://github.com/ambisinister/itg-3d-dancing-bot) by ambisinister, commit `de85f73`:
`public/js/rating.js` and `tools/body-rating.py`. Its author explains them in [this article](https://planetbanatt.net/articles/itg_ratings).

What we changed:

- It is in Rust.
- The feet come from the caller, and not from the solver of the original. Grooverr takes them from [`rssp`](https://github.com/pnn64/rssp).
- A foot is in the middle of its panels.
- The weights are fitted to those feet. So the ratings differ from those of the original.
- The term for the speed of a foot over a distance is gone, because the fit gave it no weight.

## License

MIT, see [LICENSE](LICENSE). The rest of Grooverr has another license.
