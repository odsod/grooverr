# Zenius-I-vanisher

- Site: https://zenius-i-vanisher.com (checked 2026-12-28 by opening five pages;
  nothing downloaded)
- Simfiles for the official DDR games, and packs from users.

## Structure

- **Every simfile that we saw belongs to a category.** A category is a game, such
  as "Dance Dance Revolution (AC) (Japan)", a user's pack, such as "7guys1pack",
  or one user's loose songs, such as "thomas20080k's Simfiles".
- The list of user categories has about 1,150 entries.

## Access

HTML pages under `/v5.2/`. We found no API.

| Path                                          | Gives                                      |
| --------------------------------------------- | ------------------------------------------ |
| `simfiles.php?category=latest-user`           | Latest songs, with category and age        |
| `viewsimfilecategory.php?categoryid=<id>`     | The songs of a category, with difficulties |
| `viewsimfile.php?simfileid=<id>`              | One song: BPM, files, sizes, levels        |
| `download.php?type=ddrpack&categoryid=<id>`   | "Download Pack": the category. Not tested  |
| `download.php?type=ddrsimfile&simfileid=<id>` | One song. Not tested                       |

- `robots.txt` disallows all agents except Googlebot.
