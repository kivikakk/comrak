---
title: Grid table width unit
---

`--grid-table-width-unit` (`render.grid_table_width_unit`) chooses the unit of the column widths written by [`--grid-table-widths`](grid-table-widths.html).  With `percent`, the default, each column's width is its share of all the columns' widths.  With `ch`, each column's width is its width as written in the source, in display columns, as a number of `ch`.  The option has no effect unless grid table widths are enabled.

By default, widths are percentages:

```````````````````````````````` example -e grid-table --grid-table-widths
+---+-----+--+
| a | b   | c|
+---+-----+--+
.
<table>
<colgroup>
<col style="width:30%" />
<col style="width:50%" />
<col style="width:20%" />
</colgroup>
<tbody>
<tr>
<td>a</td>
<td>b</td>
<td>c</td>
</tr>
</tbody>
</table>
````````````````````````````````

With `--grid-table-width-unit ch`, they're in `ch`:

```````````````````````````````` example -e grid-table --grid-table-widths --grid-table-width-unit ch
+---+-----+--+
| a | b   | c|
+---+-----+--+
.
<table>
<colgroup>
<col style="width:3ch" />
<col style="width:5ch" />
<col style="width:2ch" />
</colgroup>
<tbody>
<tr>
<td>a</td>
<td>b</td>
<td>c</td>
</tr>
</tbody>
</table>
````````````````````````````````
