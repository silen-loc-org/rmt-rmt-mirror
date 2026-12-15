// forEach with a return inside try/finally: the inline locals are split by the finally copy.
fun f(xs: IntArray): String {
    try {
        xs.forEach { if (it > 2) return "early $it" }
    } finally {
        println("f")
    }
    return "done"
}

fun g(xs: IntArray, k: Int): Int {
    try {
        xs.forEach { if (it > k) return it * 10 }
    } finally {
        println("g $k")
    }
    return -1
}

fun main() {
    println(f(intArrayOf(1, 2, 3)))
    println(f(intArrayOf(1)))
    println(g(intArrayOf(4, 5), 3))
    println(g(intArrayOf(1), 3))
}
