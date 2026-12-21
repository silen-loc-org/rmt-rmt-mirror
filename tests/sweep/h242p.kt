typealias Predicate<T> = (T) -> Boolean
typealias Table = Map<String, List<Int>>

tailrec fun gcdTail(a: Int, b: Int): Int = if (b == 0) a else gcdTail(b, a % b)

tailrec fun findFirst(items: List<Int>, from: Int, p: Predicate<Int>): Int? {
    if (from >= items.size) return null
    if (p(items[from])) return items[from]
    return findFirst(items, from + 1, p)
}

tailrec fun reverseDigits(n: Long, acc: Long = 0): Long =
    if (n < 10) acc * 10 + n else reverseDigits(n / 10, acc * 10 + n % 10)

fun report(table: Table, threshold: Int): List<String> {
    val lines = mutableListOf<String>()
    var checked = 0

    fun isBig(v: Int): Boolean {
        checked++
        return v >= threshold
    }

    fun summarize(key: String, values: List<Int>): String {
        val big = values.count { isBig(it) }
        return "$key: $big/${values.size}"
    }

    for ((k, v) in table.toSortedMap()) lines += summarize(k, v)
    lines += "checked=$checked"
    return lines
}

fun countdownSum(start: Int): Int {
    var total = 0
    tailrec fun go(n: Int, acc: Int): Int {
        total++
        return if (n == 0) acc else go(n - 1, acc + n)
    }
    val result = go(start, 0)
    return result + total * 0
}

fun makeFilter(minLen: Int, banned: Set<String>): Predicate<String> {
    fun tooShort(s: String) = s.length < minLen
    return { s -> !tooShort(s) && s !in banned }
}

fun main() {
    println(gcdTail(84, 36))
    println(findFirst(listOf(3, 8, 12, 5), 0) { it > 5 })
    println(findFirst(listOf(1, 2), 0) { it > 5 })
    println(reverseDigits(1234))
    println(reverseDigits(90210))

    val table: Table = mapOf(
        "beta" to listOf(4, 9, 12),
        "alpha" to listOf(1, 6),
        "gamma" to emptyList()
    )
    report(table, 5).forEach { println(it) }

    println(countdownSum(10))

    val keep = makeFilter(3, setOf("tmp"))
    println(listOf("a", "tmp", "data", "io", "logs").filter(keep))

    val fibs = generateSequence(Pair(0L, 1L)) { (a, b) -> Pair(b, a + b) }
    println(fibs.take(10).map { it.first }.toList())
}
