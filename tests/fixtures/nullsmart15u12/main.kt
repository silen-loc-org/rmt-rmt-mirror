fun a() {
    var x: Int? = null
    x = x ?: 4
    println(x * 2)
}

fun b() {
    var x: Int? = null
    x = 5
    println(x + 1)
}

fun c(): Int {
    var x: Int? = null
    x = 7
    return x - 3
}

fun main() {
    a()
    b()
    println(c())
}
