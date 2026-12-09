// Private members used from lambdas inside the class: private var captured and mutated, private fun called from a lambda.
class Counter {
    private var count = 0
    private val log = mutableListOf<String>()
    private var scale: Long = 1L

    fun go(times: Int) {
        repeat(times) { i ->
            count += i
            log.add("i=$i c=$count")
        }
        val f: (Int) -> Int = { x -> x * count }
        println(f(2))
        scale *= 3
        val g = { scale + 1 }
        println(g())
    }

    fun report(): String = log.joinToString(";") + " total=" + count

    private fun bump(by: Int): Int {
        count += by
        return count
    }

    fun viaLambda(): Int = listOf(1, 2).map { bump(it) }.last()
}

fun main() {
    val c = Counter()
    c.go(4)
    println(c.report())
    println(c.viaLambda())
    println(c.report().length)
}
