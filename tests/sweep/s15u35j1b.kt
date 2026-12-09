// Sweep of row 15u35j1b: `for` over a source Iterator class, and a direct call of its boxed `next`.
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

// Row 15u35j1b2: a direct call of a member that overrides a generic member with a primitive result.
interface SourceGen<T> { fun next(): T }
class CounterGen(private var n: Int) : SourceGen<Int> {
    override fun next(): Int = n++
}
fun mainGen() {
    val c = CounterGen(3)
    println(c.next())
    val s: SourceGen<Int> = c
    println(s.next())
}
