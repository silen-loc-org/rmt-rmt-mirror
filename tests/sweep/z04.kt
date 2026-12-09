// List<Int> elements in arithmetic, comparisons, when, and as lambda inputs.
fun classify(n: Int): String = when (n) {
    0 -> "zero"
    in 1..9 -> "digit"
    else -> if (n < 0) "neg" else "big"
}

fun main() {
    val xs: List<Int> = listOf(4, -2, 0, 17, 9)
    var sum = 0
    for (x in xs) sum += x * 2
    println(sum)
    println(xs.map { it * it }.filter { it > 10 })
    println(xs.sorted())
    println(xs[0] + xs[3] * xs[1])
    println(xs[1] < xs[0] && xs[3] >= xs[4])
    for (x in xs) println(classify(x))
    val evens = xs.count { it % 2 == 0 }
    println(evens)
    println(xs.indexOf(17) + xs.lastIndex)
    val maxIdx = xs.indices.maxBy { xs[it] }
    println(maxIdx)
    val diffs = xs.zipWithNext { a, b -> b - a }
    println(diffs)
    println(xs.sumOf { it.toLong() * 1_000_000_000 })
    println(xs.filterIndexed { i, v -> i % 2 == 0 && v > 0 })
    val picked: Int = xs.firstOrNull { it > 5 } ?: 0
    when (picked) {
        17 -> println("seventeen $picked")
        else -> println("other $picked")
    }
}
