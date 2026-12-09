fun h(xs: IntArray): Int {
    var total = 0
    for (x in xs) {
        try {
            if (x == 0) continue
            if (x > 5) break
            total += x
        } finally {
            println("f$x")
        }
    }
    return total
}

fun main() {
    println(h(intArrayOf(1, 0, 2, 9, 3)))
}
