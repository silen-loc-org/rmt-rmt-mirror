fun f(xs: IntArray) {
    try {
        xs.forEach { if (it > 2) return }
    } finally {
        println("f")
    }
}

fun g(xs: IntArray): Int {
    try {
        xs.forEach { if (it > 2) return it }
    } finally {
        println("g")
    }
    return 0
}

fun main() {
    f(intArrayOf(1, 2, 3))
    f(intArrayOf(1))
    println(g(intArrayOf(1, 2, 3)))
    println(g(intArrayOf(1)))
}
