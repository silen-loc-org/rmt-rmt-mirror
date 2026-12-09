// Row 15u12a1: `++x` and `x++` as a value on an `Int?` local smart cast to `Int`.
fun a() {
    var x: Int? = null
    x = 5
    val y = x++
    val z = ++x
    println(y)
    println(z)
    println(x)
}

fun b() {
    var x: Int? = null
    x = 5
    println(++x)
    println(x++)
    println(x)
}

fun main() {
    a()
    b()
}
