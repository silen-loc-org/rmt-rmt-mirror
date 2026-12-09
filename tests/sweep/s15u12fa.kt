// Row 15u12f: `as` to a primitive of a smart-cast `Int?` local, and of an `Any` or nullable parameter.
fun f(a: Any) {
    println(a as Int)
}

fun g(a: Any?, b: Int?) {
    println(a as Int)
    println(b as Int)
}

fun main() {
    f(3)
    g(7, 8)
    var x: Int? = null
    x = 5
    println(x as Int)
}
