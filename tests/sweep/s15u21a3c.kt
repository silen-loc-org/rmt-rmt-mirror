// Row 15u21a3c: a local function that captures locals, called and recursive (its lambda calls it inside an
// inline `getOrPut`), next to a lambda of a user inline function that reads a captured local.
inline fun twice(f: (Int) -> Int): Int = f(f(1))

fun countUp(limit: Int): List<Int> {
    val seen = ArrayList<Int>()
    fun step(n: Int): Int {
        seen.add(n)
        return if (n >= limit) n else step(n + 1)
    }
    step(0)
    return seen
}

fun memoSum(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun sum(n: Int): Long {
        if (n < 2) return n.toLong()
        return cache.getOrPut(n) { sum(n - 1) + sum(n - 2) }
    }
    println("cache size before: " + cache.size)
    return { n: Int -> sum(n) }
}

fun main() {
    println(countUp(4))
    val f = memoSum()
    println(f(12))
    val base = 10
    println(twice { it + base })
}
