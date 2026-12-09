fun show(n: Int): Int {
    val a = Array(n) { print("p$it ") }
    return a.size
}

fun main() {
    println(show(3))
    val u = Array(2) { println("u") }
    println(u[1])
}
