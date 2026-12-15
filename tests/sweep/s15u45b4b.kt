// Row 15u45b4b: a local function with an inlined `getOrPut` declared before `main`, which also inlines
// `map`. Prints stable values only; the SMAP section order differs from kotlinc (see the row).
fun memo(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        if (n < 2) return n.toLong()
        return cache.getOrPut(n) { fib(n - 1) + fib(n - 2) }
    }
    return ::fib
}

fun main() {
    println((1..10).map { it * it })
    println(memo()(30))
}
