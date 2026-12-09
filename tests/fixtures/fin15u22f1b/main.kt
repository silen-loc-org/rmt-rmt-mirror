inline fun firstBig(xs: IntArray): Int {
    for (x in xs) {
        if (x > 2) return x
    }
    return -1
}

fun a(xs: IntArray): Int {
    try {
        return firstBig(xs) + 1
    } finally {
        println("a")
    }
}

fun main() {
    println(a(intArrayOf(1, 3)))
    println(a(intArrayOf(1)))
}
