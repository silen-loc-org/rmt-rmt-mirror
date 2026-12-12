class Box(val value: Int, val rest: Int)

fun a(s: String, p: Int, e: Int): String = s.substring(p, e)

fun b(s: String, p: Int): String = s.substring(p)

fun c(s: String, p: Int, e: Int): Int {
    val t = s.substring(p, e)
    return t.length
}

fun d(s: String, p: Int, e: Int) {
    println(s.substring(p, e))
}

fun f(s: String, p: Int, e: Int): Int {
    var n = 0
    var i = p
    while (i < e) {
        n = n + s.substring(i, e).length
        i++
    }
    return n
}

fun g(s: String): Int = s.substring(1).toInt()

fun h(s: String): Int {
    val x = s.substring(1).toInt()
    return x
}

fun q3(s: String): Int {
    return 1 + s.substring(1).toInt()
}

fun q4(s: String): Int {
    println(s.substring(1).toInt())
    return 0
}

fun q6(s: String): Int {
    val y = 1 + s.substring(1).toInt()
    return y
}

fun q7(s: String): Int {
    return s.substring(1).toInt()
}

fun main() {
    println(a("hello", 1, 3))
    println(b("hello", 2))
    println(c("hello", 1, 4))
    d("hello", 0, 2)
    println(f("hello", 0, 3))
    println(g("12"))
    println(h("12"))
    println(q3("12"))
    println(q4("12"))
    println(q6("12"))
    println(q7("12"))
}
