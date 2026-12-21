fun h(xs: IntArray, k: Int): Int {
    try {
        val y = k + 1
        xs.forEach { if (it > y) return it }
    } finally {
        println("h")
    }
    return 0
}

fun main() {
    println(h(intArrayOf(1, 2, 3), 1))
    println(h(intArrayOf(1), 1))
}
