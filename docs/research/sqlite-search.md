---
date: 2027-01-02
sources:
  - https://www.sqlite.org/fts5.html
  - https://www.sqlite.org/spellfix1.html
  - https://github.com/navidrome/navidrome/blob/3e8a5340003ef4da517078f491af9b76b00abf30/persistence/sql_search_fts.go
  - https://github.com/navidrome/navidrome/blob/3e8a5340003ef4da517078f491af9b76b00abf30/utils/str/normalize_fts.go
  - https://www.elastic.co/docs/reference/text-analysis/analysis-word-delimiter-graph-tokenfilter
  - https://www.elastic.co/docs/reference/text-analysis/analysis-shingle-tokenfilter
---

# SQLite: full-text search

What SQLite offers to find a word in all its spellings, such as `jpop`, `j-pop` and `j pop`, and what fits names of songs and packs best.

## What SQLite has

- **[FTS5](https://www.sqlite.org/fts5.html) is the search of SQLite.** FTS3 and FTS4 are the older ones. It is in the SQLite that `rusqlite` brings (3.54.1 with `libsqlite3-sys` 0.40).
- It has phrases, the start of a word (`pop*`), `AND`, `OR`, `NOT`, words near each other, one column only, and `bm25()` to put the best match first, with a weight for each column.
- **A tokenizer cuts text into words, and decides what is equal:**

| Tokenizer   | Does                                                        | For names of songs                                                                               |
| ----------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `unicode61` | Words of letters and digits, without capitals and accents   | The default, and what we use. `J-Pop` is the two words `j` and `pop`, so `jpop` does not find it |
| `porter`    | Also cuts English endings, such as `corrected` to `correct` | Made for English text. Names are in many languages                                               |
| `trigram`   | Any part of the text, from three characters                 | Finds `art` in `heart`, and nothing for `dj`, `x` or `方`                                        |
| `ascii`     | As `unicode61`, but knows capitals only in ASCII            | No                                                                                               |
| Our own     | Anything, also several spellings for one word               | The documented way for synonyms. It is a C interface, so it needs `unsafe` code, which we forbid |

- Options of `unicode61` can make the hyphen a part of a word. Then `J-Pop` is one word, but neither `jpop` nor `pop` finds it.
- [spellfix1](https://www.sqlite.org/spellfix1.html) finds words that are almost the same. It is an extension, and not in SQLite itself.

## What others do

- **Navidrome, a music server, has this since 2026 with FTS5 and `unicode61`.** It solves `a-ha`, `AC/DC` and `R.E.M.` without a tokenizer of its own:
  - **In the index:** one more column with other spellings. A word with signs in it is there without them too: `AC/DC` and `ACDC`. So is a letter that is not only an accent: `Bjørk` and `Bjork`.
  - **In the question:** `a-ha` becomes `("a ha" OR aha*)`.
  - Each word is asked as itself or as a start, `(love OR love*)`, so that `bm25` puts whole words first.
  - Columns have weights: the title 10, the artist 3, the other spellings 1.
  - If only signs are left of the question, such as `!!!`, it looks with `LIKE`.
- **Elasticsearch has the same ideas as filters:** `word_delimiter_graph` with `catenate_all` makes `super-duper` also `superduper`, and `shingle` joins neighbors. Its text says to use a list of
  synonyms for words such as `wi-fi`. For names, nobody can write that list.

## What we measured

Tried on 2027-01-02 with the titles, artists and packs of 17,430 songs, in Python with SQLite 3.55.0. "Joined" is the way of Navidrome, and also each two neighbors as one word, in the index and in
the question. "Last" is the same, but only the last word of the question can be the start of a word, and the others are whole. – is not measured.

| Question    | Now   | Joined | Joined, last | Trigram |
| ----------- | ----- | ------ | ------------ | ------- |
| `jpop`      | 0     | 1      | 1            | 1       |
| `j-pop`     | 1     | 1      | 1            | 1       |
| `j pop`     | 45    | 46     | 1            | 1       |
| `hardcore`  | 36    | 40     | 40           | 40      |
| `hard-core` | 1     | 40     | 40           | 40      |
| `hard core` | 1     | 40     | 40           | 40      |
| `erotic`    | 1     | 30     | 30           | 30      |
| `e-rotic`   | 29    | 30     | 30           | 30      |
| `max300`    | 1     | 9      | 9            | 9       |
| `max 300`   | 8     | 9      | 9            | 9       |
| `dan rev`   | 1,267 | 1,268  | 3            | 1       |
| `dj`        | 805   | –      | –            | 0       |
| `art`       | 167   | –      | –            | 755     |

- **Only the words with signs, as Navidrome does, is not enough:** `hard core` still finds 1. The neighbors are needed for that.
- **Neighbors add little that is wrong:** 281 more hits for the 300 most common words of titles, which have about 35,000.
- `j pop` finds 45 songs now because of every `j...` with every `pop...`. With "last", it finds what `jpop` finds. The price is `dan rev`.
- **Size and time do not matter here:** the index has 6.9 MB and not 3.4 MB, is built in 0.2 s, and the slowest question took 4 ms. An index for the starts of words (`prefix`) made it 11.2 MB and saved at most 2 ms.
- With weights alone, `heart` gives "Heartbeatz" first. With `(heart OR heart*)`, "Heart To Heart" is first.

Then we tried the rule in Rust, with each three neighbors as one word too, and with the genre, for the same songs. The numbers are by title, artist and pack:

| Question                 | Now   | By name | With the genre |
| ------------------------ | ----- | ------- | -------------- |
| `jpop`                   | 0     | 1       | 17             |
| `j-pop`                  | 1     | 1       | 17             |
| `j pop`                  | 45    | 1       | 19             |
| `hardcore`               | 36    | 37      | 125            |
| `hard core`              | 1     | 37      | 126            |
| `ddr`                    | 514   | 515     | 515            |
| `d.d.r`                  | 1     | 515     | 515            |
| `dancedancerevolution`   | 917   | 2,169   | 2,169          |
| `dance dance revolution` | 1,258 | 2,172   | 2,214          |

- The 300 common words have 175 more hits than now. The index has 7.0 MB and not 2.5 MB, and the slowest question took 3 ms.
- `j pop` still finds a few more than `jpop`: those with a `J` and a `Pop...` in two places.

### Genres

- 2,798 of 17,430 songs (16%) say a genre, in 156 of 301 packs. It is free text with 875 different values, such as `trance`, `dark psytrance` and `drum & bass`.
- So it is too rare and too free for a filter. But it finds much that the names do not:

| Word       | By name | Only by genre |
| ---------- | ------- | ------------- |
| `eurobeat` | 70      | 45            |
| `trance`   | 85      | 319           |
| `kpop`     | 6       | 71            |
| `jpop`     | 1       | 16            |

- Of the sites that we have read, only [ArrowCloud](arrowcloud.md) has a field for it.

## What this means for Grooverr

- FTS5 with `unicode61` stays. Trigrams, an extension or another search engine, such as Tantivy, solve nothing more here.
- More spellings belong in a column of the index, and in the question, both from one function.
- The names of packs, publications, events and step artists do not use FTS5 but `has_words()`, which reads each name. The page has a third way for packs, which finds any part of a word. So the same words
  can find different things in each place.
- The genre can be one more column of the search.
