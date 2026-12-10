// Cache of computed values: a companion object memo, a secondary constructor chain, and Long memoised recursion.
class Fib private constructor(private val memo: MutableMap<Int, Long>, val label: String) {
    constructor() : this(HashMap(), "fresh")
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }, "seeded")

    init {
        require(memo.containsKey(0)) { "memo needs base case" }
    }

    fun get(n: Int): Long {
        require(n >= 0) { "negative index $n" }
        memo[n]?.let { return it }
        val v = get(n - 1) + get(n - 2)
        memo[n] = v
        return v
    }

    fun size(): Int = memo.size

    companion object {
        private var instances = 0
        private val shared: Fib by lazy { Fib().also { instances++ } }

        fun shared(): Fib = shared

        fun instanceCount(): Int = instances + 1
    }
}

fun collatzLength(start: Long, cache: MutableMap<Long, Int>): Int {
    if (start == 1L) return 1
    cache[start]?.let { return it }
    val next = if (start % 2 == 0L) start / 2 else 3 * start + 1
    val len = 1 + collatzLength(next, cache)
    cache[start] = len
    return len
}

tailrec fun gcdLoop(a: Long, b: Long): Long = if (b == 0L) a else gcdLoop(b, a % b)

tailrec fun countDown(n: Int, acc: List<Int> = emptyList()): List<Int> =
    if (n == 0) acc else countDown(n - 1, acc + n)

fun main() {
    val f = Fib()
    println(f.get(10))
    println(f.get(50))
    println("size=${f.size()} label=${f.label}")
    println(Fib(7L).get(5))
    println(Fib(7L).label)
    println(runCatching { f.get(-1) }.exceptionOrNull()?.message)

    println(Fib.shared().get(30))
    println(Fib.shared().get(31) - Fib.shared().get(30))
    println(Fib.instanceCount())

    val cache = HashMap<Long, Int>()
    var best = 1L
    var bestLen = 0
    for (s in 1L..30L) {
        val len = collatzLength(s, cache)
        if (len > bestLen) {
            bestLen = len
            best = s
        }
    }
    println("best=$best len=$bestLen cached=${cache.size}")

    println(gcdLoop(1071L, 462L))
    println(gcdLoop(17L, 5L))
    println(countDown(5))
    println(countDown(0))
    println(countDown(3, listOf(99)))

    val big = (1..90).fold(Pair(0L, 1L)) { (a, b), _ -> Pair(b, a + b) }
    println(big.first)
    println(Long.MAX_VALUE - big.first > 0)
    println(Fib(3L).get(2) * 1000)
}
