fun ai(n: Int) = Integer.valueOf(n)

fun al(n: Long) = java.lang.Long.valueOf(n)

fun takes(x: Int): Int = x

fun list(n: Int): List<Int> = listOf(ai(n))

fun str(n: Int): String? = ai(n)?.toString()

fun plus(n: Int): Int? = ai(n)?.plus(1)

fun lstr(n: Long): String? = al(n)?.toString()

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
    println(list(4))
    println(str(4))
    println(plus(4))
    println(lstr(4L))
    println(var1(4))
    println(var2(4))
    println(var3(4))
}
