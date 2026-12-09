// A property compound on a receiver that is not read in place (row 15u36i2a): the receiver is stored in a temporary,
// which the `get` and the `set` read, for a field of a field and for a `var` local.
class Cell(var n: Int)
class Holder(var cell: Cell)

fun main() {
    val h = Holder(Cell(1))
    h.cell.n += 41
    var c = Cell(2)
    c.n += 3
    println(h.cell.n + c.n)
}
