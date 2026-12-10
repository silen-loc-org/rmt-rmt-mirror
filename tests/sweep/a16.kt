// Custom iterators: a Fibonacci iterable, a step range, operator iterator, and lazy sequences.
class Fib(private val limit: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = object : Iterator<Int> {
        private var a = 0
        private var b = 1

        override fun hasNext(): Boolean = a <= limit

        override fun next(): Int {
            val out = a
            val nb = a + b
            a = b
            b = nb
            return out
        }
    }
}

class StepRange(val from: Int, val to: Int, val step: Int) {
    operator fun iterator(): Iterator<Int> = object : Iterator<Int> {
        var cur = from

        override fun hasNext() = if (step > 0) cur <= to else cur >= to

        override fun next(): Int {
            val v = cur
            cur += step
            return v
        }
    }
}

class Pager(private val pages: List<String>) {
    operator fun iterator() = pages.iterator()
}

fun firstOver(limit: Int): Int? {
    for (f in Fib(100000)) {
        if (f > limit) return f
    }
    return null
}

fun main() {
    val fibs = mutableListOf<Int>()
    for (f in Fib(30)) fibs.add(f)
    println(fibs)
    println(Fib(10).count { it % 2 == 0 })
    println(Fib(50).last())
    for (v in StepRange(10, 1, -3)) print("$v ")
    println()
    var s = 0
    for (v in StepRange(1, 20, 4)) s += v
    println(s)
    for (p in Pager(listOf("intro", "body", "end"))) println(p.uppercase())
    println(firstOver(1000))
    val squares = generateSequence(1) { it + 1 }.map { it * it }.takeWhile { it < 60 }.toList()
    println(squares)
    val lazyRes = (1..Int.MAX_VALUE).asSequence().filter { it % 7 == 0 }.map { it * 2 }.take(3).toList()
    println(lazyRes)
    val it2 = listOf("a", "b", "c").iterator()
    val parts = StringBuilder()
    while (it2.hasNext()) {
        parts.append(it2.next())
        if (it2.hasNext()) parts.append("/")
    }
    println(parts)
    println(Fib(5).zip(listOf(0, 2, 4, 6, 8)).map { (x, y) -> x + y })
}
