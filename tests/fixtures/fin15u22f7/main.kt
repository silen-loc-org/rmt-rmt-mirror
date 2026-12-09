fun w(xs: IntArray): Int {
    var total = 0
    for (x in xs) {
        for (y in xs) {
            try {
                if (y == x) continue
                if (y > 7) break
                total += y
            } finally {
                println("f")
            }
        }
    }
    return total
}

fun main() {
    println(w(intArrayOf(1, 2, 9)))
}
