import kotlin.math.abs
import kotlin.math.sqrt

data class Item(val id: Int, val weight: Int, val value: Int)

class Knapsack(private val capacity: Int) {
    fun best(items: List<Item>): Pair<Int, List<Int>> {
        val n = items.size
        val dp = Array(n + 1) { IntArray(capacity + 1) }
        for (i in 1..n) {
            val it = items[i - 1]
            for (w in 0..capacity) {
                dp[i][w] = dp[i - 1][w]
                if (it.weight <= w) {
                    val cand = dp[i - 1][w - it.weight] + it.value
                    if (cand > dp[i][w]) dp[i][w] = cand
                }
            }
        }
        val chosen = ArrayList<Int>()
        var w = capacity
        for (i in n downTo 1) {
            if (dp[i][w] != dp[i - 1][w]) {
                chosen.add(items[i - 1].id)
                w -= items[i - 1].weight
            }
        }
        return dp[n][capacity] to chosen.sorted()
    }
}

fun isPrimeSieve(limit: Int): BooleanArray {
    val composite = BooleanArray(limit + 1)
    var i = 2
    while (i * i <= limit) {
        if (!composite[i]) {
            var j = i * i
            while (j <= limit) {
                composite[j] = true
                j += i
            }
        }
        i++
    }
    return BooleanArray(limit + 1) { it >= 2 && !composite[it] }
}

fun newton(target: Double): Double {
    var x = target
    var iter = 0
    while (abs(x * x - target) > 1e-9 && iter < 100) {
        x = (x + target / x) / 2
        iter++
    }
    return x
}

fun pascalRow(n: Int): List<Long> {
    var row = listOf(1L)
    repeat(n) {
        row = listOf(1L) + row.zipWithNext { a, b -> a + b } + listOf(1L)
    }
    return row
}

fun lcsLength(a: String, b: String): Int {
    val prev = IntArray(b.length + 1)
    for (ca in a) {
        val cur = IntArray(b.length + 1)
        for (j in 1..b.length) {
            cur[j] = if (ca == b[j - 1]) prev[j - 1] + 1 else maxOf(prev[j], cur[j - 1])
        }
        prev.indices.forEach { prev[it] = cur[it] }
    }
    return prev[b.length]
}

fun main() {
    val items = listOf(Item(1, 3, 40), Item(2, 4, 50), Item(3, 2, 30), Item(4, 5, 60))
    val (value, ids) = Knapsack(7).best(items)
    println("value=$value ids=$ids")
    println(Knapsack(0).best(items))

    val primes = isPrimeSieve(60).withIndex().filter { it.value }.map { it.index }
    println(primes)
    println(primes.zipWithNext { a, b -> b - a }.maxOrNull())

    println(String.format("%.6f", newton(2.0)))
    println(newton(144.0).toInt())
    println(sqrt(2.0) * sqrt(2.0) == 2.0)
    println(pascalRow(6))
    println(pascalRow(30).last())

    println(lcsLength("ABCBDAB", "BDCABA"))
    println(lcsLength("", "xyz"))
    println(lcsLength("kotlin", "kotlin"))

    val matrix = Array(3) { r -> IntArray(3) { c -> (r + 1) * (c + 2) } }
    val transposed = Array(3) { r -> IntArray(3) { c -> matrix[c][r] } }
    println(transposed.joinToString(" ") { it.joinToString(",") })
    val diag = (0 until 3).sumOf { matrix[it][it] }
    println(diag)
    println(matrix.sumOf { row -> row.count { it % 2 == 0 } })
}
