# ecam-settings

Access to the parameters in the EEPROM of the machine.

- `image`: reads all pages and finds the newest values
- `page`: format of a page, and the places of the current ones
- `parameters`: table of all parameters with their limits, the settings of the firmware and the changes by the program
- `writer`: writes changed groups
- `id`: internal and external identifiers of the parameters

The EEPROM has 128 pages of 32 bytes. Each page stands for itself and has a group of up to 12 parameters of 16 bits or 6 of 32 bits:

| Bytes | Content                                                                                     |
| ----- | ------------------------------------------------------------------------------------------- |
| 0–3   | Number of the group in bits 0 to 5, format 1 in bits 6 and 7, number of the change above it |
| 4–27  | Values, 0 behind the last one                                                               |
| 28–31 | CRC-32/MPEG-2 of the bytes 0 to 27                                                          |

All numbers are little endian. Any page can have any of the 43 groups. The page with the largest number of the change counts.

`Writer` collects changes for 200 ms. It writes a changed group to a free page, reads it back, and then writes a second page with the same
number. Two pages always keep the newest values of a group, or during a change the newest and the last ones, so that a loss of the
supply damages only a free page. The free pages take turns, which spreads the wear. The next start writes a missing second page. A page
that does not hold its bytes is left out, and after ten failures only a new change starts the group again.

An EEPROM without a page of each of the groups 0 to 41, or with a part that could not be read, is never written. A later group has its
defaults until its first pages are written, so that a new version can add groups.

The parameters 500 to 508 contain the serial number of the machine, which the debug output hides.
