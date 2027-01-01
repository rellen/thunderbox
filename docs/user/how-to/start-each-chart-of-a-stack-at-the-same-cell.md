# Show one moment at the same column of each chart

This guide puts one moment at the same column of each chart of a stack. You can
then compare the charts from the top to the bottom. A stack is the set of panels
that hold the same columns of the grid, one above another.

Each chart keeps a column for the labels of its values at its left edge. It plans
the width of that column from its own unit and range. Two charts of a
stack can therefore start at different cells.

![Two charts stand in one column, under no rule. The two charts start at different cells.](../../media/stack_none.gif)

In this picture, the chart `cpu` writes `100%` as its widest label, and the chart
`network in` writes `100B/s`. The chart `cpu` therefore starts two cells to the
left of the chart `network in`.

## Give the charts one start

1. Give each chart of the stack the same `x` and the same `w` in its field
   `grid`.
2. Add the field `align` at the top of the dashboard file, above the first
   table:

   ```toml
   title = "system"
   align = "column"
   ```

3. Run the program with your dashboard file.

![The same two charts stand under the rule `align = "column"`. Both charts start at the same cell.](../../media/stack_column.gif)

In this picture, both charts start at the same cell, and one moment stands at
the same column on both axes of time.

## Know the limits of the rule

- The rule reaches the panels of the kind `timeseries` alone. A panel of the kind
  `strip` can hold several charts on one axis of time. The guide
  [Show several charts in one panel](show-several-charts-in-one-panel.md) shows
  it.
- The rule does not reach a chart that states `axis = "inside"` or
  `axis = "inside right"`, because that chart has no label column.
- The stack takes the widest label column of its charts. A chart gives no more
  than a third of its width to the labels. To make the column narrower, add the
  field `label_width` to each chart of the stack. The guide
  [Give a chart the room of its axis](give-a-chart-the-room-of-its-axis.md#give-the-label-column-a-fixed-width)
  gives the steps.

## Pages for the facts and the reasons

- [The dashboard file](../reference/dashboard-file.md#field-align) states the
  field `align`.
- [The time series panel](../reference/panels/timeseries.md#the-label-column)
  states how a chart plans the width of its label column.
