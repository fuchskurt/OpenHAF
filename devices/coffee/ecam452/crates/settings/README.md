# ecam-settings

Access to the parameters in the EEPROM of the machine.

- `image`: reads all pages and finds the newest values
- `page`: format of a page, and the places of the current ones
- `parameters`: values of all parameters, the settings of the firmware and the changes by the program
- `limits`: defaults and valid values by the meaning of a parameter
- `table`: places of the parameters in the groups
- `writer`: writes changed groups
- `id`: numbers of the parameters
- `groups`: sets of groups, for the writer and for both clients

The EEPROM has 128 pages of 32 bytes. Each page stands for itself and has a group of up to 12 parameters of 16 bits or 6 of 32 bits:

| Bytes | Content                                                                                     |
| ----- | ------------------------------------------------------------------------------------------- |
| 0–3   | Number of the group in bits 0 to 5, format 1 in bits 6 and 7, number of the change above it |
| 4–27  | Values, 0 behind the last one                                                               |
| 28–31 | CRC-32/MPEG-2 of the bytes 0 to 27                                                          |

All numbers are little endian. Any page can have any of the 59 groups. The page with the largest number of the change counts.

`Writer` collects changes for 200 ms. It writes a changed group to a free page, reads it back, and then writes a second page with the same
number. Two pages always keep the newest values of a group, or during a change the newest and the last ones, so that a loss of the
supply damages only a free page. The free pages take turns, which spreads the wear. The next start writes a missing second page. A page
that does not hold its bytes is left out, and after ten failures only a new change starts the group again.

An EEPROM without a page of each of the groups 0 to 41, or with a part that could not be read, is never written. A later group has its
defaults until its first pages are written, so that a new version can add groups.

## Groups

| Groups | Parameters   | Width   | Contents                                                                                                                              |
| ------ | ------------ | ------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| 0–5    | 0 to 61      | 16 bits | Settings of the machine and learned values                                                                                            |
| 6–11   | 500 to 1014  | 32 bits | Identity, counters of water, grounds and care                                                                                         |
| 12–19  | 2000 to 2089 | 16 bits | Counters of the drinks                                                                                                                |
| 20–31  | 3000 to 3068 | 32 bits | Pulses of the drinks                                                                                                                  |
| 32–34  | 4000 to 5005 | 16 bits | Further counters                                                                                                                      |
| 35–41  | 7000 to 7509 | 32 bits | Values since the last care                                                                                                            |
| 42     | 8000 to 8005 | 32 bits | Energy, coffee, time, starts, rinse water, cold brews                                                                                 |
| 43–50  | 9000 to 9047 | 32 bits | 9000: active profile, active beans, brightness and display. Then 47 [changed recipes](../../docs/protocol.md#recipes), one value each |
| 51–54  | 9048 to 9071 | 32 bits | Four profiles, one in each group: name of 16 bytes, 50 favourites                                                                     |
| 55–58  | 9072 to 9095 | 32 bits | Four beans, one in each group: name of 16 bytes, what they change                                                                     |

[Settings](../../docs/protocol.md#settings) has the bits of 9000 to 9095. Their default is 0: the first profile, no beans, full
brightness, the recipes of the firmware, no names and no favourites. Profiles and beans do not cross a page, so a loss of the supply leaves
either the old or the new one.

## Room and wear

| Pages | Use                                                                                 |
| ----- | ----------------------------------------------------------------------------------- |
| 128   | All                                                                                 |
| 86    | Groups 0 to 42, each twice                                                          |
| 32    | Groups 43 to 58, each twice                                                         |
| 10    | Free. A change needs one of them, and up to 9 more if pages do not hold their bytes |

All 200 recipes of a size, 50 drinks for 4 profiles, would need 34 groups, and the number of a group has room for 5 more. So only changes
are kept.

A page is free again once a newer one has replaced it, so the free pages and the two of the changed group take turns. If only one group
changes, 12 pages share its writes. A coffee with milk changes about 12 groups, and the group 42 changes about twice a minute while the
machine is on. With 20 drinks and 8 hours a day these are about 2400 writes, at most 200 for each page. A page with 1000000 writes then
lasts for 13 years in the worst case. With an hour a day it is at most 60 writes, or 45 years.

The parameters 500 to 508 contain the serial number of the machine, which the debug output hides.
