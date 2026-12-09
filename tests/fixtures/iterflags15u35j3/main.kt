// An override of a library interface member (`hasNext()` of `Iterator<Int>`) in a named class: its
// metadata flags carry the return value status, as kotlinc writes them.
class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

fun main() {
    val c = Countdown(3)
    while (c.hasNext()) println(c.next())
}
