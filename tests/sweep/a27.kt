// Generic sorting and searching: insertion, merge and quick sort, binary search, and memoized recursion.
fun <T : Comparable<T>> insertionSort(xs: MutableList<T>) {
    for (i in 1 until xs.size) {
        val key = xs[i]
        var j = i - 1
        while (j >= 0 && xs[j] > key) {
            xs[j + 1] = xs[j]
            j--
        }
        xs[j + 1] = key
    }
}

fun <T : Comparable<T>> mergeSort(xs: List<T>): List<T> {
    if (xs.size <= 1) return xs
    val mid = xs.size / 2
    val left = mergeSort(xs.subList(0, mid))
    val right = mergeSort(xs.subList(mid, xs.size))
    val out = ArrayList<T>(xs.size)
    var i = 0
    var j = 0
    while (i < left.size && j < right.size) {
        if (left[i] <= right[j]) out.add(left[i++]) else out.add(right[j++])
    }
    while (i < left.size) out.add(left[i++])
    while (j < right.size) out.add(right[j++])
    return out
}

fun quickSort(xs: IntArray, lo: Int = 0, hi: Int = xs.size - 1) {
    if (lo >= hi) return
    val pivot = xs[(lo + hi) ushr 1]
    var i = lo
    var j = hi
    while (i <= j) {
        while (xs[i] < pivot) i++
        while (xs[j] > pivot) j--
        if (i <= j) {
            val t = xs[i]
            xs[i] = xs[j]
            xs[j] = t
            i++
            j--
        }
    }
    quickSort(xs, lo, j)
    quickSort(xs, i, hi)
}

fun binarySearch(xs: IntArray, target: Int): Int {
    var lo = 0
    var hi = xs.size - 1
    while (lo <= hi) {
        val mid = (lo + hi) / 2
        when {
            xs[mid] == target -> return mid
            xs[mid] < target -> lo = mid + 1
            else -> hi = mid - 1
        }
    }
    return -(lo + 1)
}

private val memo = HashMap<Pair<Int, Int>, Long>()

fun paths(r: Int, c: Int): Long {
    if (r == 0 || c == 0) return 1L
    memo[r to c]?.let { return it }
    val v = paths(r - 1, c) + paths(r, c - 1)
    memo[r to c] = v
    return v
}

fun main() {
    val words = mutableListOf("pear", "fig", "apple", "kiwi")
    insertionSort(words)
    println(words)
    println(mergeSort(listOf(5, 3, 9, 1, 3)))
    println(mergeSort(listOf("b", "a")))
    val nums = intArrayOf(9, -2, 7, 0, 7, 3, 11)
    quickSort(nums)
    println(nums.joinToString(" "))
    println(binarySearch(nums, 7))
    println(binarySearch(nums, 4))
    println(binarySearch(nums, 100))
    println(paths(3, 3))
    println(paths(16, 16))
    println(memo.size)
    val sortedDesc = mergeSort(nums.toList()).asReversed()
    println(sortedDesc.take(3))
}
