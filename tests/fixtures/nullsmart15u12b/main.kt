fun a() {
    var x: Int? = 5
    x = x ?: 4
    println(x * 2)
}

fun b() {
    var x: Int? = 5
    x = 6
    println(x)
}

fun main() {
    a()
    b()
}
