fun fill(): Int {
    var i = 0
    val xs = IntArray(5)
    while (true) {
        if (i >= xs.size) break
        xs[i] = i * i
        i++
    }
    return xs[4]
}

fun first(n: Int): Int {
    var i = 0
    while (true) {
        i++
        if (i > n) break
    }
    return i
}

fun find(n: Int): Int {
    var i = 0
    while (true) {
        if (i * i >= n) return i
        i++
    }
}

fun main() {
    println(fill())
    println(first(4))
    println(find(10))
}
