fun h(xs: IntArray): Int {
    var total = 0
    xs.forEach { x ->
        try {
            if (x > 1) return@forEach
            total += x
        } finally {
            println("lab$x")
        }
    }
    return total
}

fun r(n: Int) {
    repeat(n) { i ->
        try {
            if (i == 1) return@repeat
            println("i$i")
        } finally {
            println("r$i")
        }
    }
}

fun main() {
    println(h(intArrayOf(1, 2, 3)))
    println(h(intArrayOf(1)))
    r(3)
}
