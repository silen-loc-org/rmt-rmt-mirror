// Recursion and tailrec: gcd, binary search, digit sums, a tailrec loop with an accumulator, and memo.
tailrec fun gcd(a: Long, b: Long): Long = if (b == 0L) a else gcd(b, a % b)

tailrec fun binarySearch(xs: IntArray, target: Int, lo: Int = 0, hi: Int = xs.size - 1): Int {
    if (lo > hi) return -(lo + 1)
    val mid = (lo + hi) ushr 1
    return when {
        xs[mid] == target -> mid
        xs[mid] < target -> binarySearch(xs, target, mid + 1, hi)
        else -> binarySearch(xs, target, lo, mid - 1)
    }
}

tailrec fun digitSum(n: Long, acc: Int = 0): Int =
    if (n < 10) acc + n.toInt() else digitSum(n / 10, acc + (n % 10).toInt())

fun hanoi(n: Int, from: Char, to: Char, via: Char, moves: MutableList<String>) {
    if (n == 0) return
    hanoi(n - 1, from, via, to, moves)
    moves.add("$from->$to")
    hanoi(n - 1, via, to, from, moves)
}

fun permutations(items: List<Char>): List<String> {
    if (items.size <= 1) return listOf(items.joinToString(""))
    val out = ArrayList<String>()
    for (i in items.indices) {
        val rest = items.filterIndexed { j, _ -> j != i }
        for (p in permutations(rest)) out.add(items[i] + p)
    }
    return out
}

val memo = HashMap<Int, Long>()

fun ways(n: Int): Long {
    if (n < 0) return 0L
    if (n == 0) return 1L
    memo[n]?.let { return it }
    val r = ways(n - 1) + ways(n - 2) + ways(n - 3)
    memo[n] = r
    return r
}

fun flattenNested(x: Any?): List<Int> = when (x) {
    null -> emptyList()
    is Int -> listOf(x)
    is List<*> -> x.flatMap { flattenNested(it) }
    else -> emptyList()
}

fun main() {
    println(gcd(1071L, 462L))
    println(gcd(17L, 0L))
    println(gcd(Long.MAX_VALUE, 1L))

    val sorted = intArrayOf(1, 3, 5, 7, 9, 11)
    println(binarySearch(sorted, 7))
    println(binarySearch(sorted, 4))
    println(binarySearch(sorted, 100))
    println(binarySearch(intArrayOf(), 1))

    println(digitSum(9875L))
    println(digitSum(Long.MAX_VALUE))

    val moves = mutableListOf<String>()
    hanoi(3, 'A', 'C', 'B', moves)
    println(moves.size)
    println(moves.take(4))

    val perms = permutations(listOf('a', 'b', 'c'))
    println(perms)
    println(permutations(listOf('x', 'y', 'z', 'w')).size)

    println(ways(10))
    println(ways(40))
    println(memo.size > 30)

    println(flattenNested(listOf(1, listOf(2, listOf(3, null)), "skip", listOf(listOf(4)))))
    println(flattenNested(null))
}
