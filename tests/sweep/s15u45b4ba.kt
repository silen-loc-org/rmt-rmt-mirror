// A local function that calls getOrPut (inlined from Maps.kt) in a member-free top-level function,
// next to a map over a range in main (inlined from _Collections.kt). Stable output only.
fun memo(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        return cache.getOrPut(n) { n.toLong() * 2 }
    }
    return ::fib
}

fun main() {
    println((1..10).map { it + 1 })
    val f = memo()
    println(f(3))
    println(f(3) + f(7))
}
