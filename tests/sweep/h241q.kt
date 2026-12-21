fun quickSort(xs: IntArray, lo: Int = 0, hi: Int = xs.size - 1) {
    if (lo >= hi) return
    val pivot = xs[(lo + hi) / 2]
    var i = lo
    var j = hi
    while (i <= j) {
        while (xs[i] < pivot) i++
        while (xs[j] > pivot) j--
        if (i <= j) {
            val tmp = xs[i]
            xs[i] = xs[j]
            xs[j] = tmp
            i++
            j--
        }
    }
    quickSort(xs, lo, j)
    quickSort(xs, i, hi)
}

fun mergeSort(xs: List<String>): List<String> {
    if (xs.size <= 1) return xs
    val mid = xs.size / 2
    val left = mergeSort(xs.subList(0, mid))
    val right = mergeSort(xs.subList(mid, xs.size))
    val out = ArrayList<String>(xs.size)
    var a = 0
    var b = 0
    while (a < left.size && b < right.size) {
        if (left[a] <= right[b]) out.add(left[a++]) else out.add(right[b++])
    }
    while (a < left.size) out.add(left[a++])
    while (b < right.size) out.add(right[b++])
    return out
}

fun bubbleSort(xs: MutableList<Int>): Int {
    var swaps = 0
    for (i in 0 until xs.size) {
        for (j in 0 until xs.size - 1 - i) {
            if (xs[j] > xs[j + 1]) {
                val t = xs[j]
                xs[j] = xs[j + 1]
                xs[j + 1] = t
                swaps++
            }
        }
    }
    return swaps
}

fun binarySearch(xs: IntArray, target: Int): Int {
    var lo = 0
    var hi = xs.size - 1
    while (lo <= hi) {
        val mid = (lo + hi) ushr 1
        when {
            xs[mid] == target -> return mid
            xs[mid] < target -> lo = mid + 1
            else -> hi = mid - 1
        }
    }
    return -(lo + 1)
}

fun insertionSortDesc(xs: Array<Double>) {
    for (i in 1 until xs.size) {
        val key = xs[i]
        var j = i - 1
        while (j >= 0 && xs[j] < key) {
            xs[j + 1] = xs[j]
            j--
        }
        xs[j + 1] = key
    }
}

fun main() {
    val nums = intArrayOf(9, -2, 14, 0, 7, 7, 3, -8)
    quickSort(nums)
    println(nums.joinToString(" "))
    println(binarySearch(nums, 7))
    println(binarySearch(nums, 5))
    println(mergeSort(listOf("pear", "fig", "apple", "kiwi", "banana")))
    val list = mutableListOf(5, 1, 4, 2, 3)
    println("swaps=${bubbleSort(list)} list=$list")
    val ds = arrayOf(1.5, 3.25, 0.5, 2.0)
    insertionSortDesc(ds)
    println(ds.toList())
    println(mergeSort(emptyList()).size)
    val sorted = nums.sortedDescending()
    println(sorted.take(3))
}
