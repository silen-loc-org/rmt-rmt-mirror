// A discarded call of a member that returns its wrapper (`next()` of an `Iterator<Int>` class returns `Integer`) as the
// branch of an `if` statement without `else`, of a `Unit` `if` with `else`, of a `Unit` `when`, and as a `while` body.
class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

fun main() {
    val it = Countdown(4)
    val c = it.hasNext()
    if (c) it.next()
    if (!c) { it.next() } else { println("else") }
    println("x")
    if (c) {
        it.next()
    } else {
        println("e")
    }
    println("y")
    val k = it.hasNext()
    when {
        k -> it.next()
        else -> println("no")
    }
    while (it.hasNext()) it.next()
    println("z")
    println(it.hasNext())
}
