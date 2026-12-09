fun squareAt(n: Int): Int {
    val a = Array(n) { it * it }
    return a[n - 1]
}

fun grid(): Int {
    val g = Array(2) { IntArray(3) }
    g[1][2] = 5
    return g[1][2] + g[0][0] + g.size
}

fun boxedWrite(): Int {
    val a = Array(3) { 0 }
    a[1] = 5
    return a[1] + a[0]
}

fun sized(n: Int): Int {
    var m = n
    val a = Array(m) { it }
    m = 1
    return a.size + m
}

fun main() {
    println(squareAt(4))
    println(grid())
    println(boxedWrite())
    println(sized(3))
    val names = Array(2) { "n$it" }
    println(names[1])
    val n = arrayOfNulls<String>(2)
    println(n.size)
    val d = DoubleArray(3) { it * 0.5 }
    println(d[2])
}
