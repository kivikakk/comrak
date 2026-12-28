use std::fmt;
use std::rc::Rc;

use unicode_width::UnicodeWidthChar;

use crate::cm::{CommonMarkFormatter, Escaping, tight_container};
use crate::node_matches;
use crate::nodes::{GridTableColumn, GridTableSection, Node, NodeValue, TableAlignment};
use crate::parser::TAB_STOP;
use crate::parser::grid_table::layout::trim_end;

const AREA_FACTOR: usize = 16;
const AREA_SLACK: usize = 1 << 16;

struct Rect {
    top: usize,
    left: usize,
    bottom: usize,
    right: usize,
    lines: Vec<String>,
}

fn widest(lines: &[String]) -> usize {
    lines
        .iter()
        .map(|line| {
            line.chars()
                .map(|c| {
                    if c == '\t' {
                        TAB_STOP
                    } else {
                        c.width().unwrap_or(0)
                    }
                })
                .sum()
        })
        .max()
        .unwrap_or(0)
}

fn offsets(sizes: &[usize]) -> Vec<usize> {
    let mut offsets = vec![0];
    for size in sizes {
        offsets.push(offsets.last().unwrap() + size + 1);
    }
    offsets
}

fn area_allowance(root: Node<'_>) -> usize {
    let source: usize = root
        .descendants()
        .map(|node| {
            let ast = node.data();
            match ast.value {
                NodeValue::GridTable(ref table) => {
                    let width = table.columns.iter().map(|c| c.width + 1).sum::<usize>() + 1;
                    (ast.sourcepos.end.line - ast.sourcepos.start.line + 1) * width
                }
                NodeValue::Text(ref literal) => literal.len(),
                NodeValue::HtmlInline(ref literal) => literal.len(),
                NodeValue::Code(ref code) => code.literal.len(),
                NodeValue::CodeBlock(ref code) => code.literal.len(),
                NodeValue::HtmlBlock(ref html) => html.literal.len(),
                _ => 0,
            }
        })
        .sum();
    AREA_FACTOR * source + AREA_SLACK
}

fn direct_tight(table: Node<'_>) -> bool {
    table.parent().is_some_and(|p| {
        node_matches!(p, NodeValue::Item(..) | NodeValue::TaskItem(..)) && tight_container(p)
    })
}

fn absorbs(node: Node<'_>) -> bool {
    let mut current = Some(node);
    while let Some(node) = current {
        match node.data().value {
            NodeValue::Paragraph | NodeValue::Table(..) => return true,
            NodeValue::HtmlBlock(ref html) if matches!(html.block_type, 6 | 7) => return true,
            NodeValue::GridTable(..) => return false,
            _ => {}
        }
        current = node.last_child().filter(|child| child.data().value.block());
    }
    false
}

#[derive(Clone, PartialEq)]
enum Slot {
    Covered,
    Char(char),
    Cluster(String),
}

impl Slot {
    fn join(&mut self, c: char) {
        match self {
            Slot::Covered => *self = Slot::Cluster(c.to_string()),
            Slot::Char(base) => *self = Slot::Cluster(String::from_iter([*base, c])),
            Slot::Cluster(s) => s.push(c),
        }
    }

    fn write(&self, line: &mut String) {
        match self {
            Slot::Covered => {}
            Slot::Char(c) => line.push(*c),
            Slot::Cluster(s) => line.push_str(s),
        }
    }
}

struct Drawing {
    columns: Vec<GridTableColumn>,
    cells: Vec<Rect>,
    xs: Vec<usize>,
    ys: Vec<usize>,
    rules: Vec<usize>,
    alignment_line: usize,
}

impl Drawing {
    fn new(columns: Vec<GridTableColumn>, sections: &[GridTableSection], cells: Vec<Rect>) -> Self {
        let mut widths: Vec<usize> = columns
            .iter()
            .map(|c| match c.alignment {
                TableAlignment::None => c.width.max(1),
                _ => c.width.max(3),
            })
            .collect();
        let mut heights = vec![1; sections.len()];
        for cell in &cells {
            if cell.right == cell.left + 1 {
                widths[cell.left] = widths[cell.left].max(widest(&cell.lines) + 1);
            }
            if cell.bottom == cell.top + 1 {
                heights[cell.top] = heights[cell.top].max(cell.lines.len());
            }
        }
        for cell in &cells {
            let need = widest(&cell.lines) + 1;
            let have =
                widths[cell.left..cell.right].iter().sum::<usize>() + cell.right - cell.left - 1;
            if have < need {
                widths[cell.right - 1] += need - have;
            }
            let have =
                heights[cell.top..cell.bottom].iter().sum::<usize>() + cell.bottom - cell.top - 1;
            if have < cell.lines.len() {
                heights[cell.bottom - 1] += cell.lines.len() - have;
            }
        }

        let xs = offsets(&widths);
        let ys = offsets(&heights);

        let mut rules = vec![];
        if let Some(last_head) = sections.iter().rposition(|&s| s == GridTableSection::Head) {
            rules.push(ys[last_head + 1]);
        }
        if let Some(first_foot) = sections.iter().position(|&s| s == GridTableSection::Foot) {
            rules.push(ys[first_foot]);
            rules.push(ys[sections.len()]);
        }
        let alignment_line = rules.iter().copied().min().unwrap_or(0);

        Drawing {
            columns,
            cells,
            xs,
            ys,
            rules,
            alignment_line,
        }
    }

    fn width(&self) -> usize {
        self.xs.last().unwrap() + 1
    }

    fn height(&self) -> usize {
        self.ys.last().unwrap() + 1
    }

    fn lines(&self, origin: usize) -> impl Iterator<Item = String> {
        let mut pending = self.cells.iter().peekable();
        let mut active = vec![];
        let mut row = vec![];
        (0..self.height()).map(move |y| {
            active.retain(|cell: &&Rect| self.ys[cell.bottom] >= y);
            while let Some(cell) = pending.next_if(|cell| self.ys[cell.top] == y) {
                active.push(cell);
            }
            row.clear();
            row.resize(self.width(), Slot::Char(' '));
            self.draw_borders(&mut row, y, &active);
            self.draw_content(&mut row, y, &active, origin);

            let mut line = String::new();
            for slot in &row {
                slot.write(&mut line);
            }
            line
        })
    }

    fn draw_borders(&self, row: &mut [Slot], y: usize, active: &[&Rect]) {
        let edge = |cell: &Rect| y == self.ys[cell.top] || y == self.ys[cell.bottom];
        for cell in active {
            let (x0, x1) = (self.xs[cell.left], self.xs[cell.right]);
            if edge(cell) {
                row[x0 + 1..x1].fill(Slot::Char('-'));
            } else {
                row[x0] = Slot::Char('|');
                row[x1] = Slot::Char('|');
            }
        }
        for cell in active.iter().filter(|cell| edge(cell)) {
            row[self.xs[cell.left]] = Slot::Char('+');
            row[self.xs[cell.right]] = Slot::Char('+');
        }
        if self.rules.contains(&y) {
            for slot in row.iter_mut().filter(|slot| **slot == Slot::Char('-')) {
                *slot = Slot::Char('=');
            }
        }
        if y == self.alignment_line {
            self.draw_alignments(row);
        }
    }

    fn draw_alignments(&self, row: &mut [Slot]) {
        let corner = Slot::Char('+');
        for (&x, column) in self.xs.iter().zip(&self.columns) {
            if column.alignment == TableAlignment::None || row[x] != corner {
                continue;
            }
            let next = (x + 1..row.len()).find(|&x| row[x] == corner).unwrap();
            if matches!(
                column.alignment,
                TableAlignment::Left | TableAlignment::Center
            ) {
                row[x + 1] = Slot::Char(':');
            }
            if matches!(
                column.alignment,
                TableAlignment::Right | TableAlignment::Center
            ) {
                row[next - 1] = Slot::Char(':');
            }
        }
    }

    fn draw_content(&self, row: &mut [Slot], y: usize, active: &[&Rect], origin: usize) {
        for cell in active.iter().filter(|cell| y > self.ys[cell.top]) {
            let Some(line) = cell.lines.get(y - self.ys[cell.top] - 1) else {
                continue;
            };
            let mut x = self.xs[cell.left] + 2;
            for c in line.chars() {
                let span = if c == '\t' {
                    TAB_STOP - (origin + x) % TAB_STOP
                } else {
                    c.width().unwrap_or(0)
                };
                if span == 0 {
                    row[x - 1].join(c);
                    continue;
                }
                row[x] = Slot::Char(c);
                row[x + 1..x + span].fill(Slot::Covered);
                x += span;
            }
        }
    }
}

impl<'a> CommonMarkFormatter<'a, '_, '_, '_> {
    fn format_grid_cells(&mut self, table: Node<'a>, cells: &[Rect]) -> fmt::Result {
        let tight = self.in_tight_list_item;
        let blank_before = table
            .previous_sibling()
            .is_some_and(|previous| !direct_tight(table) || absorbs(previous));
        self.in_tight_list_item = !blank_before;
        self.blankline();
        for cell in cells {
            self.blankline();
            for line in &cell.lines {
                if line.is_empty() {
                    self.blankline();
                } else {
                    self.output(line, false, Escaping::Literal)?;
                    self.in_tight_list_item = false;
                    self.cr();
                }
            }
        }
        self.in_tight_list_item = tight;
        self.blankline();
        Ok(())
    }

    pub(super) fn format_grid_table(&mut self, table: Node<'a>) -> fmt::Result {
        if self.grid_area.get().is_none() {
            self.grid_area.set(Some(area_allowance(self.analysis.root)));
        }

        let columns = match table.data().value {
            NodeValue::GridTable(ref table) => table.columns.clone(),
            _ => unreachable!(),
        };

        let mut sections = vec![];
        let mut cells = vec![];
        for (r, row) in table.children().enumerate() {
            let NodeValue::GridTableRow(section) = row.data().value else {
                unreachable!()
            };
            sections.push(section);
            for cell in row.children() {
                let NodeValue::GridTableCell(ref value) = cell.data().value else {
                    unreachable!()
                };
                let mut content = String::new();
                let mut formatter = CommonMarkFormatter::within(
                    Rc::clone(&self.analysis),
                    cell,
                    self.options,
                    &mut content,
                );
                formatter.width = 0;
                formatter.allow_wrap = false;
                formatter.directive_depth = self.directive_depth;
                formatter.grid_area = Rc::clone(&self.grid_area);
                formatter.format(cell)?;
                let mut lines: Vec<String> =
                    content.lines().map(|l| trim_end(l).to_string()).collect();
                while lines.last().is_some_and(|l| l.is_empty()) {
                    lines.pop();
                }
                cells.push(Rect {
                    top: r,
                    left: value.column,
                    bottom: r + value.rowspan,
                    right: value.column + value.colspan,
                    lines,
                });
            }
        }

        let drawing = Drawing::new(columns, &sections, cells);
        let remaining = self.grid_area.get().unwrap();
        let area = drawing.width().saturating_mul(drawing.height());
        if area > remaining {
            return self.format_grid_cells(table, &drawing.cells);
        }
        self.grid_area.set(Some(remaining - area));

        let direct_tight = direct_tight(table);
        let indent = match table.previous_sibling() {
            _ if !direct_tight => 0,
            Some(previous) if node_matches!(previous, NodeValue::GridTable(..)) => {
                3 - self.grid_table_indent
            }
            _ => 1,
        };
        self.grid_table_indent = indent;
        let origin = self.prefix.len() + indent;

        let tight = self.in_tight_list_item;
        let blank_before = table
            .previous_sibling()
            .is_some_and(|previous| !direct_tight || absorbs(previous));
        self.in_tight_list_item = !blank_before;
        self.blankline();
        for line in drawing.lines(origin) {
            self.output(&" ".repeat(indent), false, Escaping::Literal)?;
            self.output(&line, false, Escaping::Literal)?;
            self.in_tight_list_item = tight;
            self.cr();
        }
        self.blankline();
        if !direct_tight && table.next_sibling().is_some() {
            self.in_tight_list_item = false;
            self.output("", false, Escaping::Literal)?;
            self.in_tight_list_item = tight;
        }
        Ok(())
    }
}
