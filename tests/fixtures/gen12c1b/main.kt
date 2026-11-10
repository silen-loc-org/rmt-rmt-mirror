fun <T> keep(n: Int, a: T): T {
    return a
}

fun <T> show(a: T) {
    println(a)
}

fun <T> first(a: T, b: T): T = a

fun main() {
    println(keep(3, "x"))
    println(keep(4, 5))
    show("y")
    show(6)
    println(first(7, 8))
    println(first("p", "q"))
}
