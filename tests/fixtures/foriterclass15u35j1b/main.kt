// `for (v in it)` over a source class that is an `Iterator` (not an `Iterable`): no `iterator()` call, the
// value is its own iterator, `hasNext` and `next` are the class's own (derived from kotlinc output).
class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

class Words(private val words: List<String>) : Iterator<String> {
    private var at = 0
    override fun hasNext(): Boolean = at < words.size
    override fun next(): String = words[at++]
}

fun main() {
    for (i in Countdown(3)) println("tick $i")
    var total = 0
    for (v in Countdown(4)) {
        if (v == 2) continue
        total += v
    }
    println(total)
    for (w in Words(listOf("a", "b"))) print(w)
    println()
    val it = Countdown(1)
    println(it.next())
}
