// `Array(n) { init }` and `IntArray(n) { init }` are loops in kotlinc (ArrayConstructorLowering), and the
// elements of an `Array<Int>` are boxed.
fun squareAt(n: Int): Int {
    val a = Array(n) { it * it }
    return a[n - 1]
}

fun names(): Array<String> = Array(3) { "n$it" }

fun nulls(): Int {
    val s = arrayOfNulls<String>(3)
    return s.size
}

fun grid(): Int {
    val g = Array(2) { IntArray(3) }
    g[1][2] = 5
    return g[1][2] + g[0][0] + g.size
}

fun ints(): Int {
    val b = IntArray(4) { it * 3 }
    return b[3]
}

fun longs(): Long {
    val l = LongArray(2) { it.toLong() * 3L }
    return l[1]
}

fun doubles(): Double {
    val d = DoubleArray(3) { it * 0.5 }
    return d[2]
}

fun flags(): Boolean {
    val f = BooleanArray(2) { it > 0 }
    return f[1]
}

fun chars(): Char {
    val c = CharArray(3) { 'a' + it }
    return c[2]
}

fun captured(x: Int): Int {
    val a = Array(3) { x + it }
    return a[2]
}

fun sized(n: Int): Int {
    var m = n
    val a = Array(m) { it }
    m = 1
    return a.size + m
}

fun empty(): Int {
    val a = Array(0) { it }
    return a.size
}

fun writeBoxed(): Int {
    val a = Array(3) { 0 }
    a[1] = 5
    return a[1] + a[0]
}

fun summed(): Int {
    val a = Array(3) { it * 2 }
    return a.sum()
}

fun joined(): String {
    val a = Array(3) { it * 2 }
    return a.joinToString()
}

fun main() {
    println(squareAt(4))
    println(names()[2])
    println(nulls())
    println(grid())
    println(ints())
    println(longs())
    println(doubles())
    println(flags())
    println(chars())
    println(captured(10))
    println(sized(3))
    println(empty())
    println(writeBoxed())
    println(summed())
    println(joined())
}
