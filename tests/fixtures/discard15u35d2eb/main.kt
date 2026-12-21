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
}
