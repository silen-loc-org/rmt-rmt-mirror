class Tally { var n = 0; private set; var label = "t"; get() = field.uppercase(); fun add() { n += 2 } }
var total = 1; private set
fun grow() { total *= 3 }
fun main() {
    val t = Tally()
    t.add()
    t.add()
    println(t.n)
    println(t.label)
    grow()
    println(total)
}
