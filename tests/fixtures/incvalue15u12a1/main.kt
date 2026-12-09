fun a() {
    var x: Int? = null
    x = 5
    ++x
    println(x)
}

fun b() {
    var x: Int? = null
    x = 5
    val y = x++
    val z = ++x
    println(y)
    println(z)
    println(x)
}

fun c() {
    var x: Int? = null
    x = 5
    println(++x)
}

fun d() {
    var x: Int? = null
    x = 5
    println(x++)
}

fun e() {
    var x: Int? = null
    x = 5
    val y = x--
    println(y)
}

fun main() {
    a()
    b()
    c()
    d()
    e()
}
