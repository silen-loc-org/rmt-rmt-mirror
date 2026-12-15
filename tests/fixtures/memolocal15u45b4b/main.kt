fun memo(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        return cache.getOrPut(n) { n.toLong() }
    }
    return ::fib
}

fun main() {
    println((1..10).map { it + 1 })
    println(memo()(3))
}
