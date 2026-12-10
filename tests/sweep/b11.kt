// Data classes as map keys and values: copy, destructuring, equality in maps, and grouping.
data class Point(val x: Int, val y: Int) {
    operator fun plus(o: Point): Point = Point(x + o.x, y + o.y)
}

data class Cell(val pos: Point, val kind: Char)

data class Order(val customer: String, val item: String, val qty: Int)

data class Totals(val count: Int, val units: Int) {
    fun merge(other: Totals): Totals = Totals(count + other.count, units + other.units)
}

fun grid(rows: List<String>): Map<Point, Cell> {
    val out = HashMap<Point, Cell>()
    rows.forEachIndexed { y, row ->
        row.forEachIndexed { x, ch ->
            val p = Point(x, y)
            out[p] = Cell(p, ch)
        }
    }
    return out
}

fun neighbors(p: Point): List<Point> {
    val deltas = listOf(Point(0, 1), Point(1, 0), Point(0, -1), Point(-1, 0))
    return deltas.map { p + it }
}

fun main() {
    val cells = grid(listOf("#.#", "..#", "#.."))
    println(cells.size)
    val walls = cells.filterValues { it.kind == '#' }.keys.sortedBy { it.y * 10 + it.x }
    println(walls)

    val start = Point(1, 1)
    val open = neighbors(start).count { cells[it]?.kind == '.' }
    println("open neighbors=$open")

    val (p, kind) = cells.getValue(Point(2, 1))
    println("p=$p kind=$kind")
    val (x, y) = p
    println(x + y)

    val moved = cells.getValue(Point(0, 0)).copy(kind = '@')
    println(moved)
    println(moved.pos == Point(0, 0))
    println(cells.getValue(Point(0, 0)).kind)

    val orders = listOf(
        Order("ann", "pen", 2),
        Order("ben", "ink", 1),
        Order("ann", "pad", 5),
        Order("cy", "pen", 3),
        Order("ben", "pen", 4)
    )
    val perCustomer = HashMap<String, Totals>()
    for (o in orders) {
        val t = Totals(1, o.qty)
        perCustomer[o.customer] = perCustomer[o.customer]?.merge(t) ?: t
    }
    for ((name, t) in perCustomer.toSortedMap()) {
        println("$name -> $t")
    }

    val byItem = orders.groupBy({ it.item }, { it.qty })
    println(byItem.mapValues { (_, qs) -> qs.sum() }.toSortedMap())

    val keyed = mapOf(Point(1, 2) to "a", Point(1, 2).copy() to "b")
    println(keyed.size)
    println(keyed[Point(1, 2)])

    val uniqueOrders = orders.toSet()
    println(uniqueOrders.size)
    val first = orders.first()
    val bumped = first.copy(qty = first.qty + 1)
    println(bumped)
    println(first.hashCode() == Order("ann", "pen", 2).hashCode())
    println(orders.map { it.customer }.distinct())
    println(Point(3, 4) + Point(-1, -1) == Point(2, 3))
}
