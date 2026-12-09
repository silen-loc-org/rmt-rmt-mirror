// Custom iterators: an Iterator class, an Iterable with operator iterator(), and an extension iterator.
class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

class Span(val from: Int, val to: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = object : Iterator<Int> {
        private var cur = from
        override fun hasNext() = cur <= to
        override fun next(): Int = cur++
    }
}

class Stepper(private val values: List<String>) {
    operator fun iterator(): Iterator<String> = values.asReversed().iterator()
}

fun Span.contains2(v: Int): Boolean {
    for (x in this) if (x == v) return true
    return false
}

fun main() {
    for (i in Countdown(3)) println("tick $i")
    println(Countdown(4).asSequence().map { it * 10 }.toList())
    val span = Span(5, 8)
    var total = 0
    for (x in span) total += x
    println(total)
    println(span.toList().reversed())
    println(span.contains2(7) to span.contains2(9))
    for (s in Stepper(listOf("a", "b", "c"))) print(s)
    println()
    val it = Countdown(1)
    println(it.next())
    try {
        it.next()
    } catch (e: NoSuchElementException) {
        println("end: ${e.message}")
    }
    val pairs = span.zip(Countdown(3).asSequence().toList())
    println(pairs)
    println(span.filter { it % 2 == 0 }.map { it.toString() })
    val iter = span.iterator()
    var skipped = 0
    while (iter.hasNext()) {
        val v = iter.next()
        if (v < 7) skipped++
    }
    println(skipped)
}
