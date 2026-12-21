// A discarded call of a member that returns its wrapper (`next()` of an `Iterator<Int>` class returns `Integer`):
// the value is popped without its unboxing, as a statement, as a `try` body, and as a `try` value that is used.
class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

class Ticks(private var t: Long) : Iterator<Long> {
    override fun hasNext(): Boolean = t > 0L
    override fun next(): Long {
        if (!hasNext()) throw NoSuchElementException("ticks")
        return t--
    }
}

fun main() {
    val it = Countdown(4)
    it.next()
    println("x")
    try {
        it.next()
    } catch (e: NoSuchElementException) {
        println("end")
    }
    val v = try {
        it.next()
    } catch (e: NoSuchElementException) {
        0
    }
    println(v)
    val ticks = Ticks(2L)
    ticks.next()
    try {
        ticks.next()
        ticks.next()
    } catch (e: NoSuchElementException) {
        println("ticks: ${e.message}")
    }
    println(it.next() + 10)
    println(it.hasNext())
}
