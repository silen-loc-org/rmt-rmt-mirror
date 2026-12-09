fun firstAbove(n: Int): Int {
    var i = 0
    while (true) {
        i++
        if (i > n) break
    }
    return i
}

fun squares(n: Int): Int {
    var i = 0
    val xs = IntArray(n)
    while (true) {
        if (i >= xs.size) break
        xs[i] = i * i
        i++
    }
    return xs[n - 1]
}

fun main() {
    println(firstAbove(4))
    println(squares(6))
}
