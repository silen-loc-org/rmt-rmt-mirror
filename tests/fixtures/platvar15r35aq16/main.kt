fun ai(n: Int) = Integer.valueOf(n)

fun takes(x: Int): Int = x

fun val1(n: Int): Int {
    val v = ai(n)
    return takes(v)
}

fun var1(n: Int): Int {
    var v = ai(n)
    return takes(v)
}

fun var2(n: Int): Int {
    var v = ai(n)
    v = ai(n + 1)
    return takes(v)
}

fun var3(n: Int): Int {
    var v = ai(n)
    val k = takes(v) + 1
    return k
}

fun main() {
    println(val1(4))
    println(var1(4))
    println(var2(4))
    println(var3(4))
}
