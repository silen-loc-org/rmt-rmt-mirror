fun prefixSums(a: IntArray): IntArray {
    val p = IntArray(a.size + 1)
    for (i in a.indices) p[i + 1] = p[i] + a[i]
    return p
}

fun rangeSum(p: IntArray, lo: Int, hi: Int): Int = p[hi + 1] - p[lo]

fun lowerBound(a: IntArray, size: Int, x: Int): Int {
    var lo = 0
    var hi = size
    while (lo < hi) {
        val mid = (lo + hi) ushr 1
        if (a[mid] < x) lo = mid + 1 else hi = mid
    }
    return lo
}

fun coinWays(coins: IntArray, target: Int): Long {
    val ways = LongArray(target + 1)
    ways[0] = 1L
    for (c in coins) {
        for (v in c..target) ways[v] += ways[v - c]
    }
    return ways[target]
}

fun lengthOfLis(a: IntArray): Int {
    val tails = IntArray(a.size)
    var len = 0
    for (x in a) {
        val pos = lowerBound(tails, len, x)
        tails[pos] = x
        if (pos == len) len++
    }
    return len
}

fun knapsack(weights: IntArray, values: IntArray, cap: Int): Int {
    val best = IntArray(cap + 1)
    for (i in weights.indices) {
        for (w in cap downTo weights[i]) {
            best[w] = maxOf(best[w], best[w - weights[i]] + values[i])
        }
    }
    return best[cap]
}

fun longestCommon(a: String, b: String): Int {
    val dp = Array(a.length + 1) { IntArray(b.length + 1) }
    for (i in 1..a.length) {
        for (j in 1..b.length) {
            dp[i][j] = if (a[i - 1] == b[j - 1]) dp[i - 1][j - 1] + 1 else maxOf(dp[i - 1][j], dp[i][j - 1])
        }
    }
    return dp[a.length][b.length]
}

fun main() {
    val data = intArrayOf(3, -1, 4, 1, -5, 9, 2, -6)
    val p = prefixSums(data)
    println(p.toList())
    println("sum 1..4 = ${rangeSum(p, 1, 4)}, total = ${rangeSum(p, 0, data.size - 1)}")

    val sorted = intArrayOf(1, 3, 3, 5, 8, 13, 21)
    println("lower 3 = ${lowerBound(sorted, sorted.size, 3)}")
    println("lower 4 = ${lowerBound(sorted, sorted.size, 4)}")
    println("lower 99 = ${lowerBound(sorted, sorted.size, 99)}")
    println("java search 8 = ${java.util.Arrays.binarySearch(sorted, 8)}")
    println("java search 7 = ${java.util.Arrays.binarySearch(sorted, 7)}")

    println("ways to 10 with 1,2,5: ${coinWays(intArrayOf(1, 2, 5), 10)}")
    println("ways to 100 with 1,5,10,25,50: ${coinWays(intArrayOf(1, 5, 10, 25, 50), 100)}")

    println("lis: ${lengthOfLis(intArrayOf(10, 9, 2, 5, 3, 7, 101, 18))}")
    println("knapsack: ${knapsack(intArrayOf(1, 3, 4, 5), intArrayOf(1, 4, 5, 7), 7)}")
    println("lcs: ${longestCommon("ABCBDAB", "BDCABA")}")

    val sortedCopy = data.sortedArray()
    println(sortedCopy.joinToString(" ") + " max=${sortedCopy.max()} min=${sortedCopy.min()}")
    println(data.indices.count { data[it] < 0 })
}
