fun fact(n: Long): Long = factAcc(n, 1L)

tailrec fun factAcc(n: Long, acc: Long): Long =
    if (n <= 1L) acc else factAcc(n - 1, acc * n)

tailrec fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

tailrec fun findIndex(xs: List<String>, target: String, i: Int = 0): Int =
    when {
        i >= xs.size -> -1
        xs[i] == target -> i
        else -> findIndex(xs, target, i + 1)
    }

fun sumAll(vararg nums: Int): Int {
    var s = 0
    for (n in nums) s += n
    return s
}

fun joinWith(sep: String, vararg parts: String, suffix: String = "."): String =
    parts.joinToString(sep) + suffix

fun countArgs(first: String, vararg rest: Long): String = "$first:${rest.size}:${rest.sum()}"

fun localHelpers(limit: Int): List<Int> {
    val seen = mutableSetOf<Int>()
    fun visit(n: Int): Boolean = seen.add(n)
    fun collatzStep(n: Int): Int = if (n % 2 == 0) n / 2 else 3 * n + 1
    var cur = 27
    var steps = 0
    while (cur != 1 && steps < limit) {
        visit(cur)
        cur = collatzStep(cur)
        steps++
    }
    return seen.sorted().take(5) + steps
}

fun makeCounter(start: Int, step: Int): () -> Int {
    var value = start
    return {
        val out = value
        value += step
        out
    }
}

fun compose(vararg fs: (Int) -> Int): (Int) -> Int =
    fs.fold({ x: Int -> x }) { acc, f -> { x -> f(acc(x)) } }

class Digits(val n: Long) {
    fun digitsSum(): Int {
        tailrec fun go(v: Long, acc: Int): Int = if (v == 0L) acc else go(v / 10, acc + (v % 10).toInt())
        return go(n, 0)
    }
}

fun main() {
    println(fact(10))
    println(fact(20))
    println(fact(1))
    println(gcd(1071, 462))
    println(gcd(17, 5))
    println(findIndex(listOf("a", "b", "c"), "c"))
    println(findIndex(listOf("a"), "z"))
    println(sumAll())
    println(sumAll(1, 2, 3))
    val arr = intArrayOf(10, 20)
    println(sumAll(*arr, 5))
    println(joinWith("-", "x", "y", "z"))
    println(joinWith("+", "solo", suffix = "!"))
    println(joinWith(", "))
    println(countArgs("n"))
    println(countArgs("m", 4L, 5L, 9_000_000_000L))
    println(localHelpers(100))
    println(localHelpers(3))

    val c1 = makeCounter(5, 3)
    val c2 = makeCounter(0, -1)
    println(listOf(c1(), c1(), c1(), c2(), c2()))

    val f = compose({ it + 1 }, { it * 10 }, { it - 3 })
    println(f(0))
    println(f(4))
    println(Digits(9_876_543_210L).digitsSum())
    println(Digits(-5).digitsSum())
}
