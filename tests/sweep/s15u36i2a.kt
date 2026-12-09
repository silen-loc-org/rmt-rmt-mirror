// A property compound on a receiver that is read (row 15u36i2a): the receiver is stored in a temporary, which the
// `get` and the `set` read; a field of a field, a call result, and a `var` local. An object or companion is not copied.
class Cell(var n: Int)
class Holder(var cell: Cell) {
    fun cellNow(): Cell = cell
}

object Shared {
    var count = 0
}

fun main() {
    val h = Holder(Cell(1))
    h.cell.n += 41
    var c = Cell(2)
    c.n += 3
    h.cellNow().n -= 4
    Shared.count += 2
    println(h.cell.n + c.n + Shared.count)
}
